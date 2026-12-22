use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::domain::{Account, ScanCompleteness};

use super::contract::{
    AuthState, CapabilityEntry, CapabilitySupport, Connector, ConnectorError, ConnectorMetadata,
    ConnectorPage, DataCategory, RateBudgetPolicy,
};

/// Synthetic mock connector for development and tests (clearly labelled `is_synthetic: true`).
pub struct SyntheticMockConnector {
    metadata: ConnectorMetadata,
    auth: Mutex<AuthState>,
    responses: Mutex<HashMap<(String, Option<String>), Result<ConnectorPage, ConnectorError>>>,
    calls: AtomicUsize,
}

impl SyntheticMockConnector {
    pub fn new(policy: RateBudgetPolicy) -> Self {
        Self {
            metadata: ConnectorMetadata {
                connector_id: "synthetic_mock".to_string(),
                display_name: "Synthetic Test Connector".to_string(),
                version: "1.0.0".to_string(),
                platform: "synthetic".to_string(),
                verified_at: "2026-12-20T00:00:00Z".to_string(),
                source_doc_url: "internal://tests/synthetic_mock".to_string(),
                is_synthetic: true,
                capabilities: vec![
                    CapabilityEntry {
                        category: DataCategory::Relationships,
                        support: CapabilitySupport::Supported,
                        required_scopes: vec!["synthetic:read".to_string()],
                        notes: "Synthetic fixture edges only".to_string(),
                    },
                    CapabilityEntry {
                        category: DataCategory::ProfileFields,
                        support: CapabilitySupport::Supported,
                        required_scopes: vec!["synthetic:read".to_string()],
                        notes: "Synthetic profile fields".to_string(),
                    },
                    CapabilityEntry {
                        category: DataCategory::PrivateContent,
                        support: CapabilitySupport::Unsupported,
                        required_scopes: vec![],
                        notes: "Not supported".to_string(),
                    },
                    CapabilityEntry {
                        category: DataCategory::Stories,
                        support: CapabilitySupport::Unsupported,
                        required_scopes: vec![],
                        notes: "Not supported".to_string(),
                    },
                ],
                rate_limit_policy: policy,
            },
            auth: Mutex::new(AuthState::Authorized {
                scopes: vec!["synthetic:read".to_string()],
                expires_at: None,
            }),
            responses: Mutex::new(HashMap::new()),
            calls: AtomicUsize::new(0),
        }
    }

    pub fn set_auth_state(&self, state: AuthState) {
        *self.auth.lock().unwrap() = state;
    }

    pub fn set_response(
        &self,
        account_canonical_key: &str,
        cursor: Option<&str>,
        outcome: Result<ConnectorPage, ConnectorError>,
    ) {
        self.responses.lock().unwrap().insert(
            (
                account_canonical_key.to_string(),
                cursor.map(str::to_string),
            ),
            outcome,
        );
    }

    pub fn call_count(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl Connector for SyntheticMockConnector {
    fn metadata(&self) -> &ConnectorMetadata {
        &self.metadata
    }

    fn auth_state(&self) -> AuthState {
        self.auth.lock().unwrap().clone()
    }

    fn fetch_relationship_page(
        &self,
        account: &Account,
        _requested_fields: &[String],
        cursor: Option<&str>,
    ) -> Result<ConnectorPage, ConnectorError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let guard = self.responses.lock().unwrap();
        if let Some(res) = guard.get(&(account.canonical_key.clone(), cursor.map(str::to_string))) {
            return res.clone();
        }
        Ok(ConnectorPage {
            neighbors: Vec::new(),
            next_cursor: None,
            authorization_scope: "synthetic:read".to_string(),
            completeness: ScanCompleteness::Complete,
            provenance_source: self.metadata.connector_id.clone(),
            observed_at: "2026-12-20T12:00:00Z".to_string(),
        })
    }
}
