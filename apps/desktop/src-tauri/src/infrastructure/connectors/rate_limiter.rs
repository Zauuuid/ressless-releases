use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::domain::{Account, DiscoverySource, NeighborPage, NeighborPageResult};

use super::contract::{
    AuthState, CapabilitySupport, Connector, ConnectorError, DataCategory, RateBudgetPolicy,
};

pub trait MillisClock: Send + Sync {
    fn now_ms(&self) -> u64;
}

#[derive(Debug, Default)]
pub struct SystemMillisClock;

impl MillisClock for SystemMillisClock {
    fn now_ms(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }
}

/// Deterministic millisecond clock for testing rate-limit windows without sleep.
#[derive(Debug)]
pub struct StepMillisClock {
    now: AtomicU64,
}

impl StepMillisClock {
    pub fn new(initial_ms: u64) -> Self {
        Self {
            now: AtomicU64::new(initial_ms),
        }
    }

    pub fn advance_ms(&self, delta_ms: u64) {
        self.now.fetch_add(delta_ms, Ordering::SeqCst);
    }
}

impl MillisClock for StepMillisClock {
    fn now_ms(&self) -> u64 {
        self.now.load(Ordering::SeqCst)
    }
}

/// Sliding-window rate budget limiter and exponential backoff calculator.
pub struct SourceRateLimiter {
    policy: RateBudgetPolicy,
    clock: Arc<dyn MillisClock>,
    timestamps_ms: Mutex<VecDeque<u64>>,
}

impl SourceRateLimiter {
    pub fn new(policy: RateBudgetPolicy, clock: Arc<dyn MillisClock>) -> Self {
        Self {
            policy,
            clock,
            timestamps_ms: Mutex::new(VecDeque::new()),
        }
    }

    /// Attempts to reserve a request slot. Returns `Err(retry_after_ms)` if the window is full.
    pub fn try_acquire(&self) -> Result<(), u64> {
        if self.policy.max_requests_per_window == 0 {
            return Err(self.policy.window_seconds.saturating_mul(1000).max(1));
        }
        let now = self.clock.now_ms();
        let window_ms = self.policy.window_seconds.saturating_mul(1000);
        let mut guard = self.timestamps_ms.lock().unwrap();

        while let Some(&front) = guard.front() {
            if now.saturating_sub(front) >= window_ms {
                guard.pop_front();
            } else {
                break;
            }
        }

        if guard.len() >= self.policy.max_requests_per_window as usize {
            let oldest = *guard.front().unwrap();
            let elapsed = now.saturating_sub(oldest);
            let wait = window_ms.saturating_sub(elapsed).max(1);
            return Err(wait);
        }

        guard.push_back(now);
        Ok(())
    }

    /// Computes bounded exponential backoff honoring any server-provided `retry_after_ms` floor.
    pub fn compute_backoff_ms(&self, attempt: u32, server_retry_after_ms: Option<u64>) -> u64 {
        let shift = attempt.min(16);
        let exp = self
            .policy
            .base_backoff_ms
            .saturating_mul(1_u64.checked_shl(shift).unwrap_or(u64::MAX));
        let with_floor = match server_retry_after_ms {
            Some(server_ms) => exp.max(server_ms),
            None => exp,
        };
        with_floor.min(self.policy.max_backoff_ms)
    }
}

/// Adapts a `Connector` + `SourceRateLimiter` to Phase 3's `DiscoverySource` trait.
pub struct ConnectorDiscoveryAdapter {
    connector: Arc<dyn Connector>,
    limiter: SourceRateLimiter,
}

impl ConnectorDiscoveryAdapter {
    pub fn new(connector: Arc<dyn Connector>, clock: Arc<dyn MillisClock>) -> Self {
        let policy = connector.metadata().rate_limit_policy.clone();
        Self {
            connector,
            limiter: SourceRateLimiter::new(policy, clock),
        }
    }

    pub fn limiter(&self) -> &SourceRateLimiter {
        &self.limiter
    }
}

impl DiscoverySource for ConnectorDiscoveryAdapter {
    fn source_id(&self) -> &str {
        &self.connector.metadata().connector_id
    }

    fn fetch_neighbors(
        &self,
        account: &Account,
        requested_fields: &[String],
        cursor: Option<&str>,
    ) -> NeighborPageResult {
        match self.connector.auth_state() {
            AuthState::Expired => {
                return NeighborPageResult::NotAuthorized {
                    authorization_scope: "expired".to_string(),
                    reason: "authorization_expired",
                };
            }
            AuthState::Missing => {
                return NeighborPageResult::NotAuthorized {
                    authorization_scope: "missing".to_string(),
                    reason: "authorization_missing",
                };
            }
            AuthState::Revoked => {
                return NeighborPageResult::NotAuthorized {
                    authorization_scope: "revoked".to_string(),
                    reason: "authorization_revoked",
                };
            }
            AuthState::NotRequired | AuthState::Authorized { .. } => {}
        }

        let rel_support = self
            .connector
            .metadata()
            .capabilities
            .iter()
            .find(|c| c.category == DataCategory::Relationships)
            .map(|c| c.support)
            .unwrap_or(CapabilitySupport::Unsupported);

        if matches!(
            rel_support,
            CapabilitySupport::Unsupported | CapabilitySupport::ResearchOnlyRestricted
        ) {
            return NeighborPageResult::Unavailable {
                reason: "unsupported_category",
            };
        }

        if self.limiter.try_acquire().is_err() {
            return NeighborPageResult::TransientFailure {
                error_code: "rate_limited",
            };
        }

        match self
            .connector
            .fetch_relationship_page(account, requested_fields, cursor)
        {
            Ok(page) => NeighborPageResult::Page(NeighborPage {
                neighbors: page.neighbors,
                next_cursor: page.next_cursor,
                authorization_scope: page.authorization_scope,
                completeness: page.completeness,
            }),
            Err(ConnectorError::PermissionDenied { scope }) => NeighborPageResult::NotAuthorized {
                authorization_scope: scope,
                reason: "permission_denied",
            },
            Err(ConnectorError::AuthorizationExpired) => NeighborPageResult::NotAuthorized {
                authorization_scope: "expired".to_string(),
                reason: "authorization_expired",
            },
            Err(ConnectorError::UnsupportedCategory { .. }) => NeighborPageResult::Unavailable {
                reason: "unsupported_category",
            },
            Err(ConnectorError::RateLimited { .. }) => NeighborPageResult::TransientFailure {
                error_code: "rate_limited",
            },
            Err(ConnectorError::TransientFailure { code }) => {
                NeighborPageResult::TransientFailure { error_code: code }
            }
            Err(ConnectorError::InvalidImportData { reason }) => {
                NeighborPageResult::Unavailable { reason }
            }
        }
    }
}
