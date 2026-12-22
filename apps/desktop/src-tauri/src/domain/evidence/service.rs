use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::domain::{
    AuditEvent, AuditRepository, DomainError, EvidenceItem, Investigation, InvestigationRepository,
    Snapshot, SnapshotEvidenceRepository, new_id,
};

pub const EXPORT_SCHEMA_VERSION: &str = "1.0.0";

pub const SENSITIVE_DATA_WARNING_EN: &str = "Sensitive data warning: this export may contain personal or investigation records. Store it securely and do not share it publicly or commit it to version control.";

pub const SENSITIVE_DATA_WARNING_AR: &str = "تحذير بيانات حساسة: قد يحتوي هذا التصدير على سجلات شخصية أو بيانات تحقيق. احفظه في مكان آمن ولا تشاركه علناً أو تضعه في نظام التحكم بالنسخ.";

/// Computes a lowercase `sha256:<hex>` digest over `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(7 + digest.len() * 2);
    hex.push_str("sha256:");
    for b in digest {
        hex.push_str(&format!("{b:02x}"));
    }
    hex
}

/// Verifies that raw `content` matches `item.content_hash`.
pub fn verify_evidence_integrity(item: &EvidenceItem, content: &[u8]) -> bool {
    sha256_hex(content) == item.content_hash
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InvestigationExportEnvelope {
    pub schema_version: String,
    pub exported_at: String,
    pub sensitive_data_warning_en: String,
    pub sensitive_data_warning_ar: String,
    pub investigation: Investigation,
    pub snapshots: Vec<Snapshot>,
    pub evidence_items: Vec<EvidenceItem>,
    pub content_checksum: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ExportChecksumPayload<'a> {
    schema_version: &'a str,
    exported_at: &'a str,
    investigation: &'a Investigation,
    snapshots: &'a [Snapshot],
    evidence_items: &'a [EvidenceItem],
}

pub struct EvidenceService;

impl EvidenceService {
    #[allow(clippy::too_many_arguments)]
    pub fn record_authorized_evidence<S: SnapshotEvidenceRepository + AuditRepository>(
        store: &S,
        investigation_id: &str,
        snapshot_id: Option<String>,
        item_type: &str,
        content_bytes: &[u8],
        source_uri: Option<String>,
        custody_notes: Option<String>,
        observed_at: &str,
        actor: &str,
        now_rfc3339: &str,
    ) -> Result<EvidenceItem, DomainError> {
        if investigation_id.trim().is_empty() || item_type.trim().is_empty() {
            return Err(DomainError::InvalidInput {
                reason: "investigation_id and item_type are required",
            });
        }

        let item = EvidenceItem {
            id: new_id(),
            investigation_id: investigation_id.to_string(),
            snapshot_id,
            item_type: item_type.to_string(),
            content_hash: sha256_hex(content_bytes),
            source_uri,
            custody_notes,
            observed_at: observed_at.to_string(),
            created_at: now_rfc3339.to_string(),
        };

        store.add_evidence_item(&item)?;
        store.record_audit_event(&AuditEvent {
            id: new_id(),
            actor: actor.to_string(),
            action: "record_evidence".to_string(),
            target_type: "evidence_item".to_string(),
            target_id: item.id.clone(),
            details_json: serde_json::json!({
                "investigationId": investigation_id,
                "contentHash": item.content_hash,
            })
            .to_string(),
            created_at: now_rfc3339.to_string(),
        })?;

        Ok(item)
    }

    pub fn build_investigation_export<
        S: InvestigationRepository + SnapshotEvidenceRepository + AuditRepository,
    >(
        store: &S,
        investigation_id: &str,
        actor: &str,
        now_rfc3339: &str,
    ) -> Result<InvestigationExportEnvelope, DomainError> {
        let investigation = store
            .get_investigation(investigation_id)?
            .ok_or(DomainError::NotFound)?;
        let snapshots = store.list_snapshots(investigation_id)?;
        let evidence_items = store.list_evidence_items(investigation_id)?;

        let payload_bytes = serde_json::to_vec(&ExportChecksumPayload {
            schema_version: EXPORT_SCHEMA_VERSION,
            exported_at: now_rfc3339,
            investigation: &investigation,
            snapshots: &snapshots,
            evidence_items: &evidence_items,
        })
        .map_err(|_| DomainError::StorageFailure)?;

        let content_checksum = sha256_hex(&payload_bytes);

        store.record_audit_event(&AuditEvent {
            id: new_id(),
            actor: actor.to_string(),
            action: "export_investigation".to_string(),
            target_type: "investigation".to_string(),
            target_id: investigation_id.to_string(),
            details_json: serde_json::json!({
                "schemaVersion": EXPORT_SCHEMA_VERSION,
                "contentChecksum": content_checksum,
            })
            .to_string(),
            created_at: now_rfc3339.to_string(),
        })?;

        Ok(InvestigationExportEnvelope {
            schema_version: EXPORT_SCHEMA_VERSION.to_string(),
            exported_at: now_rfc3339.to_string(),
            sensitive_data_warning_en: SENSITIVE_DATA_WARNING_EN.to_string(),
            sensitive_data_warning_ar: SENSITIVE_DATA_WARNING_AR.to_string(),
            investigation,
            snapshots,
            evidence_items,
            content_checksum,
        })
    }
}
