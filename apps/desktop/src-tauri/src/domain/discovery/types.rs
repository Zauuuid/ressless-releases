use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::domain::{
    Account, DomainError, ExplorationMode, ExplorationRunStatus, RelationshipDirection,
    ScanCompleteness, now_utc_rfc3339,
};

/// Time provider abstraction for deterministic freshness and elapsed-time tests.
pub trait Clock {
    fn now_rfc3339(&self) -> Result<String, DomainError>;
}

/// Production clock backed by UTC wall-clock time.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_rfc3339(&self) -> Result<String, DomainError> {
        now_utc_rfc3339()
    }
}

/// Deterministic clock for tests without wall-clock sleeps.
#[derive(Debug, Clone)]
pub struct FixedClock {
    now: Arc<Mutex<String>>,
}

impl FixedClock {
    pub fn new(initial_rfc3339: impl Into<String>) -> Self {
        Self {
            now: Arc::new(Mutex::new(initial_rfc3339.into())),
        }
    }

    pub fn set(&self, new_rfc3339: impl Into<String>) {
        if let Ok(mut guard) = self.now.lock() {
            *guard = new_rfc3339.into();
        }
    }
}

impl Clock for FixedClock {
    fn now_rfc3339(&self) -> Result<String, DomainError> {
        self.now
            .lock()
            .map(|g| g.clone())
            .map_err(|_| DomainError::StorageFailure)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredNeighbor {
    pub platform: String,
    pub platform_account_id: Option<String>,
    pub primary_handle: Option<String>,
    pub display_name: Option<String>,
    pub relationship_type: String,
    pub direction: RelationshipDirection,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeighborPage {
    pub neighbors: Vec<DiscoveredNeighbor>,
    pub next_cursor: Option<String>,
    pub authorization_scope: String,
    pub completeness: ScanCompleteness,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NeighborPageResult {
    Page(NeighborPage),
    NotAuthorized {
        authorization_scope: String,
        reason: &'static str,
    },
    Unavailable {
        reason: &'static str,
    },
    TransientFailure {
        error_code: &'static str,
    },
}

/// Offline-first source abstraction implemented by synthetic fixtures in Phase 3
/// and compliant connectors in Phase 4+.
pub trait DiscoverySource {
    fn source_id(&self) -> &str;
    fn fetch_neighbors(
        &self,
        account: &Account,
        requested_fields: &[String],
        cursor: Option<&str>,
    ) -> NeighborPageResult;
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveryBudgets {
    pub max_depth: i64,
    pub max_accounts: i64,
    pub max_edges: i64,
    pub max_requests: i64,
    pub max_elapsed_ms: Option<u64>,
    pub max_attempts_per_job: i64,
}

impl Default for DiscoveryBudgets {
    fn default() -> Self {
        Self {
            max_depth: 2,
            max_accounts: 500,
            max_edges: 2000,
            max_requests: 500,
            max_elapsed_ms: None,
            max_attempts_per_job: 3,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveryConfig {
    pub investigation_id: String,
    pub root_account_id: String,
    pub mode: ExplorationMode,
    pub requested_fields: Vec<String>,
    pub budgets: DiscoveryBudgets,
    pub freshness_max_age_seconds: i64,
}

/// Thread-safe cooperative pause and cancel control for an active discovery run.
#[derive(Debug, Clone, Default)]
pub struct DiscoveryControl {
    cancelled: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
}

impl DiscoveryControl {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    pub fn pause(&self) {
        self.paused.store(true, Ordering::SeqCst);
    }

    pub fn resume(&self) {
        self.paused.store(false, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst)
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    Completed,
    Cancelled,
    Paused,
    MaxAccountsReached,
    MaxEdgesReached,
    MaxRequestsReached,
    TimeBudgetExhausted,
    NotAuthorized,
    SourceUnavailable,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProgressEvent {
    pub run_id: String,
    pub status: ExplorationRunStatus,
    pub current_depth: i64,
    pub accounts_discovered: usize,
    pub relationships_discovered: usize,
    pub requests_used: i64,
    pub queued_jobs: usize,
    pub stop_reason: Option<StopReason>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DiscoverySummary {
    pub run_id: String,
    pub status: ExplorationRunStatus,
    pub stop_reason: StopReason,
    pub accounts_discovered: usize,
    pub relationships_discovered: usize,
    pub requests_used: i64,
    pub cached_reused: usize,
    pub stale_refreshed: usize,
    pub new_relationships: usize,
    pub absent_in_complete_scan: usize,
    pub inaccessible_or_unknown: usize,
    pub max_depth_reached: i64,
}
