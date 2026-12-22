use serde::{Deserialize, Serialize};

use crate::domain::{DomainError, Snapshot, SnapshotEvidenceRepository, new_id};

pub const SNAPSHOT_SCHEMA_VERSION: &str = "1.0.0";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TimelineEntry {
    pub id: String,
    pub timestamp: String,
    pub entry_type: String,
    pub title: String,
    pub source: String,
    pub authorization_scope: String,
    pub state_label: String,
    pub completeness: String,
    pub details_json: String,
}

pub struct SnapshotService;

impl SnapshotService {
    pub fn create_snapshot<S: SnapshotEvidenceRepository>(
        store: &S,
        investigation_id: &str,
        run_id: Option<String>,
        source_reference: &str,
        summary_json: &str,
        now_rfc3339: &str,
    ) -> Result<Snapshot, DomainError> {
        if investigation_id.trim().is_empty() || source_reference.trim().is_empty() {
            return Err(DomainError::InvalidInput {
                reason: "investigation_id and source_reference are required",
            });
        }

        let snapshot = Snapshot {
            id: new_id(),
            investigation_id: investigation_id.to_string(),
            run_id,
            schema_version: SNAPSHOT_SCHEMA_VERSION.to_string(),
            source_reference: source_reference.to_string(),
            summary_json: summary_json.to_string(),
            created_at: now_rfc3339.to_string(),
        };
        store.create_snapshot(&snapshot)?;
        Ok(snapshot)
    }

    /// Merges snapshots and evidence items into a deterministic newest-first timeline
    /// with visible source and timestamp on every entry.
    pub fn build_investigation_timeline<S: SnapshotEvidenceRepository>(
        store: &S,
        investigation_id: &str,
    ) -> Result<Vec<TimelineEntry>, DomainError> {
        let snapshots = store.list_snapshots(investigation_id)?;
        let evidence = store.list_evidence_items(investigation_id)?;

        let mut entries = Vec::with_capacity(snapshots.len() + evidence.len());

        for snap in snapshots {
            entries.push(TimelineEntry {
                id: snap.id,
                timestamp: snap.created_at,
                entry_type: "snapshot".to_string(),
                title: format!("Snapshot ({})", snap.schema_version),
                source: snap.source_reference,
                authorization_scope: "investigation_snapshot".to_string(),
                state_label: "recorded".to_string(),
                completeness: "complete".to_string(),
                details_json: snap.summary_json,
            });
        }

        for item in evidence {
            let details = serde_json::json!({
                "contentHash": item.content_hash,
                "sourceUri": item.source_uri,
                "custodyNotes": item.custody_notes,
                "snapshotId": item.snapshot_id,
            })
            .to_string();

            entries.push(TimelineEntry {
                id: item.id,
                timestamp: item.observed_at,
                entry_type: "evidence".to_string(),
                title: item.item_type,
                source: item
                    .source_uri
                    .unwrap_or_else(|| "local_evidence".to_string()),
                authorization_scope: "authorized_retention".to_string(),
                state_label: "verified_hash".to_string(),
                completeness: "complete".to_string(),
                details_json: details,
            });
        }

        entries.sort_by(|a, b| {
            b.timestamp
                .cmp(&a.timestamp)
                .then_with(|| b.id.cmp(&a.id))
        });

        Ok(entries)
    }
}
