use std::collections::HashMap;
use std::sync::Arc;

use crate::domain::{
    ConnectorCapability, ConnectorCapabilityRepository, DomainError, new_id,
};

use super::contract::{CapabilitySupport, Connector, ConnectorMetadata, DataCategory};

#[derive(Default)]
pub struct ConnectorRegistry {
    connectors: HashMap<String, Arc<dyn Connector>>,
}

impl ConnectorRegistry {
    pub fn new() -> Self {
        Self {
            connectors: HashMap::new(),
        }
    }

    pub fn register(&mut self, connector: Arc<dyn Connector>) {
        let id = connector.metadata().connector_id.clone();
        self.connectors.insert(id, connector);
    }

    pub fn get(&self, connector_id: &str) -> Option<Arc<dyn Connector>> {
        self.connectors.get(connector_id).cloned()
    }

    pub fn list_metadata(&self) -> Vec<ConnectorMetadata> {
        let mut list: Vec<ConnectorMetadata> = self
            .connectors
            .values()
            .map(|c| c.metadata().clone())
            .collect();
        list.sort_by(|a, b| a.connector_id.cmp(&b.connector_id));
        list
    }

    pub fn support_for(&self, connector_id: &str, category: DataCategory) -> CapabilitySupport {
        let Some(connector) = self.connectors.get(connector_id) else {
            return CapabilitySupport::Unsupported;
        };
        connector
            .metadata()
            .capabilities
            .iter()
            .find(|entry| entry.category == category)
            .map(|entry| entry.support)
            .unwrap_or(CapabilitySupport::Unsupported)
    }

    /// Persists all registered connector capability matrices into the SQLite store.
    pub fn sync_to_store<R: ConnectorCapabilityRepository>(
        &self,
        repo: &R,
        now_rfc3339: &str,
    ) -> Result<usize, DomainError> {
        let mut count = 0usize;
        for connector in self.connectors.values() {
            let meta = connector.metadata();
            let capabilities_json = serde_json::to_string(&meta.capabilities)
                .map_err(|_| DomainError::StorageFailure)?;

            repo.upsert_capability(&ConnectorCapability {
                id: new_id(),
                connector_id: meta.connector_id.clone(),
                version: meta.version.clone(),
                capabilities_json,
                verified_at: meta.verified_at.clone(),
                source_doc_url: meta.source_doc_url.clone(),
                updated_at: now_rfc3339.to_string(),
            })?;
            count += 1;
        }
        Ok(count)
    }
}
