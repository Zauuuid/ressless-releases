use std::collections::HashMap;

use serde::Deserialize;

use crate::domain::{
    Account, DiscoveredNeighbor, RelationshipDirection, ScanCompleteness, canonical_account_key,
};

use super::contract::{
    AuthState, CapabilityEntry, CapabilitySupport, Connector, ConnectorError, ConnectorMetadata,
    ConnectorPage, DataCategory, RateBudgetPolicy,
};

pub const MAX_IMPORT_BYTES: usize = 5 * 1024 * 1024;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManualEdgeRecord {
    pub source_platform: String,
    pub source_account_id: Option<String>,
    pub source_handle: Option<String>,
    pub target_platform: String,
    pub target_account_id: Option<String>,
    pub target_handle: Option<String>,
    pub relationship_type: String,
    pub direction: String,
}

/// Compliant user-supplied CSV/JSON edge importer (ADR-0003).
pub struct ManualImportConnector {
    metadata: ConnectorMetadata,
    edges_by_source: HashMap<String, Vec<DiscoveredNeighbor>>,
    page_size: usize,
    observed_at: String,
}

impl ManualImportConnector {
    fn base_metadata() -> ConnectorMetadata {
        ConnectorMetadata {
            connector_id: "manual_user_import".to_string(),
            display_name: "Manual / CSV / JSON Import".to_string(),
            version: "1.0.0".to_string(),
            platform: "manual".to_string(),
            verified_at: "2026-12-20T00:00:00Z".to_string(),
            source_doc_url: "internal://docs/decisions/0003-v0-data-sources.md".to_string(),
            is_synthetic: false,
            capabilities: vec![
                CapabilityEntry {
                    category: DataCategory::UserImport,
                    support: CapabilitySupport::Supported,
                    required_scopes: vec![],
                    notes: "User-entered or user-supplied CSV/JSON records".to_string(),
                },
                CapabilityEntry {
                    category: DataCategory::Relationships,
                    support: CapabilitySupport::Supported,
                    required_scopes: vec![],
                    notes: "Relationships supplied directly by the user".to_string(),
                },
                CapabilityEntry {
                    category: DataCategory::PrivateContent,
                    support: CapabilitySupport::Unsupported,
                    required_scopes: vec![],
                    notes: "Not applicable".to_string(),
                },
            ],
            rate_limit_policy: RateBudgetPolicy {
                max_requests_per_window: 10_000,
                window_seconds: 1,
                base_backoff_ms: 0,
                max_backoff_ms: 0,
                max_retries: 0,
            },
        }
    }

    /// Parses and validates a CSV payload into a paginated `ManualImportConnector`.
    /// Header: `source_platform,source_account_id,source_handle,target_platform,target_account_id,target_handle,relationship_type,direction`
    pub fn from_csv(
        csv_text: &str,
        page_size: usize,
        observed_at: &str,
    ) -> Result<Self, ConnectorError> {
        if csv_text.len() > MAX_IMPORT_BYTES {
            return Err(ConnectorError::InvalidImportData {
                reason: "import payload exceeds 5 MiB limit",
            });
        }
        if page_size == 0 {
            return Err(ConnectorError::InvalidImportData {
                reason: "page_size must be greater than zero",
            });
        }

        let mut lines = csv_text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty());

        let header = lines.next().ok_or(ConnectorError::InvalidImportData {
            reason: "missing CSV header",
        })?;
        if header
            != "source_platform,source_account_id,source_handle,target_platform,target_account_id,target_handle,relationship_type,direction"
        {
            return Err(ConnectorError::InvalidImportData {
                reason: "unexpected CSV header",
            });
        }

        let mut records = Vec::new();
        for line in lines {
            let cols: Vec<&str> = line.split(',').map(str::trim).collect();
            if cols.len() != 8 {
                return Err(ConnectorError::InvalidImportData {
                    reason: "CSV row must have exactly 8 columns",
                });
            }
            let opt = |s: &str| {
                if s.is_empty() {
                    None
                } else {
                    Some(s.to_string())
                }
            };
            records.push(ManualEdgeRecord {
                source_platform: cols[0].to_string(),
                source_account_id: opt(cols[1]),
                source_handle: opt(cols[2]),
                target_platform: cols[3].to_string(),
                target_account_id: opt(cols[4]),
                target_handle: opt(cols[5]),
                relationship_type: cols[6].to_string(),
                direction: cols[7].to_string(),
            });
        }

        Self::from_records(records, page_size, observed_at)
    }

    /// Parses and validates a JSON array of `ManualEdgeRecord` objects.
    pub fn from_json(
        json_text: &str,
        page_size: usize,
        observed_at: &str,
    ) -> Result<Self, ConnectorError> {
        if json_text.len() > MAX_IMPORT_BYTES {
            return Err(ConnectorError::InvalidImportData {
                reason: "import payload exceeds 5 MiB limit",
            });
        }
        if page_size == 0 {
            return Err(ConnectorError::InvalidImportData {
                reason: "page_size must be greater than zero",
            });
        }

        let records: Vec<ManualEdgeRecord> =
            serde_json::from_str(json_text).map_err(|_| ConnectorError::InvalidImportData {
                reason: "malformed JSON import payload",
            })?;

        Self::from_records(records, page_size, observed_at)
    }

    fn from_records(
        records: Vec<ManualEdgeRecord>,
        page_size: usize,
        observed_at: &str,
    ) -> Result<Self, ConnectorError> {
        let mut edges_by_source: HashMap<String, Vec<DiscoveredNeighbor>> = HashMap::new();

        for rec in records {
            let source_key = canonical_account_key(
                &rec.source_platform,
                rec.source_account_id.as_deref(),
                rec.source_handle.as_deref(),
            )
            .map_err(|_| ConnectorError::InvalidImportData {
                reason: "invalid source account identity",
            })?;

            // Validate target identity can form a canonical key
            let _target_key = canonical_account_key(
                &rec.target_platform,
                rec.target_account_id.as_deref(),
                rec.target_handle.as_deref(),
            )
            .map_err(|_| ConnectorError::InvalidImportData {
                reason: "invalid target account identity",
            })?;

            let rel_type = rec.relationship_type.trim().to_ascii_lowercase();
            if rel_type.is_empty() {
                return Err(ConnectorError::InvalidImportData {
                    reason: "relationship_type must not be empty",
                });
            }

            let direction = RelationshipDirection::from_str(&rec.direction.trim().to_ascii_lowercase())
                .ok_or(ConnectorError::InvalidImportData {
                    reason: "direction must be 'directed' or 'undirected'",
                })?;

            edges_by_source
                .entry(source_key)
                .or_default()
                .push(DiscoveredNeighbor {
                    platform: rec.target_platform.trim().to_ascii_lowercase(),
                    platform_account_id: rec.target_account_id,
                    primary_handle: rec.target_handle,
                    display_name: None,
                    relationship_type: rel_type,
                    direction,
                });
        }

        Ok(Self {
            metadata: Self::base_metadata(),
            edges_by_source,
            page_size,
            observed_at: observed_at.to_string(),
        })
    }
}

impl Connector for ManualImportConnector {
    fn metadata(&self) -> &ConnectorMetadata {
        &self.metadata
    }

    fn auth_state(&self) -> AuthState {
        AuthState::NotRequired
    }

    fn fetch_relationship_page(
        &self,
        account: &Account,
        _requested_fields: &[String],
        cursor: Option<&str>,
    ) -> Result<ConnectorPage, ConnectorError> {
        let offset: usize = match cursor {
            None => 0,
            Some(c) => c.parse::<usize>().map_err(|_| ConnectorError::InvalidImportData {
                reason: "invalid pagination cursor",
            })?,
        };

        let all = self
            .edges_by_source
            .get(&account.canonical_key)
            .map(Vec::as_slice)
            .unwrap_or(&[]);

        if offset >= all.len() {
            return Ok(ConnectorPage {
                neighbors: Vec::new(),
                next_cursor: None,
                authorization_scope: "user_supplied_import".to_string(),
                completeness: ScanCompleteness::Complete,
                provenance_source: self.metadata.connector_id.clone(),
                observed_at: self.observed_at.clone(),
            });
        }

        let end = (offset + self.page_size).min(all.len());
        let next_cursor = if end < all.len() {
            Some(end.to_string())
        } else {
            None
        };

        Ok(ConnectorPage {
            neighbors: all[offset..end].to_vec(),
            next_cursor,
            authorization_scope: "user_supplied_import".to_string(),
            completeness: ScanCompleteness::Complete,
            provenance_source: self.metadata.connector_id.clone(),
            observed_at: self.observed_at.clone(),
        })
    }
}
