use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum InvestigationStatus {
    Active,
    Archived,
    PendingDeletion,
}

impl InvestigationStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Archived => "archived",
            Self::PendingDeletion => "pending_deletion",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "active" => Some(Self::Active),
            "archived" => Some(Self::Archived),
            "pending_deletion" => Some(Self::PendingDeletion),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LinkReviewStatus {
    Unreviewed,
    Confirmed,
    Rejected,
}

impl LinkReviewStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unreviewed => "unreviewed",
            Self::Confirmed => "confirmed",
            Self::Rejected => "rejected",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "unreviewed" => Some(Self::Unreviewed),
            "confirmed" => Some(Self::Confirmed),
            "rejected" => Some(Self::Rejected),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RelationshipDirection {
    Directed,
    Undirected,
}

impl RelationshipDirection {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Directed => "directed",
            Self::Undirected => "undirected",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "directed" => Some(Self::Directed),
            "undirected" => Some(Self::Undirected),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ExplorationMode {
    Instant,
    Refresh,
    FullRecheck,
}

impl ExplorationMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Instant => "instant",
            Self::Refresh => "refresh",
            Self::FullRecheck => "full_recheck",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "instant" => Some(Self::Instant),
            "refresh" => Some(Self::Refresh),
            "full_recheck" => Some(Self::FullRecheck),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ExplorationRunStatus {
    Pending,
    Running,
    Paused,
    Completed,
    Cancelled,
    Failed,
}

impl ExplorationRunStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Running => "running",
            Self::Paused => "paused",
            Self::Completed => "completed",
            Self::Cancelled => "cancelled",
            Self::Failed => "failed",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "pending" => Some(Self::Pending),
            "running" => Some(Self::Running),
            "paused" => Some(Self::Paused),
            "completed" => Some(Self::Completed),
            "cancelled" => Some(Self::Cancelled),
            "failed" => Some(Self::Failed),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RunMemberEntityType {
    Account,
    Relationship,
}

impl RunMemberEntityType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Account => "account",
            Self::Relationship => "relationship",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "account" => Some(Self::Account),
            "relationship" => Some(Self::Relationship),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ObservationState {
    ObservedPresent,
    ObservedAbsentCompleteScan,
    Unavailable,
    NotAuthorized,
    Unverified,
}

impl ObservationState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ObservedPresent => "observed_present",
            Self::ObservedAbsentCompleteScan => "observed_absent_complete_scan",
            Self::Unavailable => "unavailable",
            Self::NotAuthorized => "not_authorized",
            Self::Unverified => "unverified",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "observed_present" => Some(Self::ObservedPresent),
            "observed_absent_complete_scan" => Some(Self::ObservedAbsentCompleteScan),
            "unavailable" => Some(Self::Unavailable),
            "not_authorized" => Some(Self::NotAuthorized),
            "unverified" => Some(Self::Unverified),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ScanCompleteness {
    Complete,
    Partial,
    Failed,
}

impl ScanCompleteness {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Complete => "complete",
            Self::Partial => "partial",
            Self::Failed => "failed",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "complete" => Some(Self::Complete),
            "partial" => Some(Self::Partial),
            "failed" => Some(Self::Failed),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CollectionJobState {
    Queued,
    Running,
    Paused,
    Completed,
    Failed,
    Cancelled,
}

impl CollectionJobState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Paused => "paused",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "queued" => Some(Self::Queued),
            "running" => Some(Self::Running),
            "paused" => Some(Self::Paused),
            "completed" => Some(Self::Completed),
            "failed" => Some(Self::Failed),
            "cancelled" => Some(Self::Cancelled),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ArchiveRestoreStatus {
    Created,
    Verified,
    Restored,
    Corrupted,
}

impl ArchiveRestoreStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::Verified => "verified",
            Self::Restored => "restored",
            Self::Corrupted => "corrupted",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "created" => Some(Self::Created),
            "verified" => Some(Self::Verified),
            "restored" => Some(Self::Restored),
            "corrupted" => Some(Self::Corrupted),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Investigation {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub status: InvestigationStatus,
    pub retention_days: Option<i64>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Subject {
    pub id: String,
    pub investigation_id: String,
    pub display_label: String,
    pub notes: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: String,
    pub platform: String,
    pub platform_account_id: Option<String>,
    pub canonical_key: String,
    pub primary_handle: Option<String>,
    pub display_name: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SubjectAccountLink {
    pub id: String,
    pub subject_id: String,
    pub account_id: String,
    pub link_type: String,
    pub confidence: String,
    pub provenance: String,
    pub review_status: LinkReviewStatus,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AccountAlias {
    pub id: String,
    pub account_id: String,
    pub handle: String,
    pub observed_from: String,
    pub observed_until: Option<String>,
    pub source: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Relationship {
    pub id: String,
    pub source_account_id: String,
    pub target_account_id: String,
    pub relationship_type: String,
    pub direction: RelationshipDirection,
    pub canonical_key: String,
    pub first_seen_at: String,
    pub last_seen_at: Option<String>,
    pub last_checked_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExplorationRun {
    pub id: String,
    pub investigation_id: String,
    pub root_account_id: String,
    pub mode: ExplorationMode,
    pub max_depth: i64,
    pub max_accounts: i64,
    pub max_edges: i64,
    pub requested_fields_json: String,
    pub budgets_json: String,
    pub status: ExplorationRunStatus,
    pub started_at: Option<String>,
    pub ended_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExplorationRunMember {
    pub id: String,
    pub run_id: String,
    pub entity_type: RunMemberEntityType,
    pub entity_id: String,
    pub discovered_depth: i64,
    pub inclusion_reason: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RelationshipObservation {
    pub id: String,
    pub relationship_id: String,
    pub run_id: Option<String>,
    pub source: String,
    pub authorization_scope: String,
    pub observation_state: ObservationState,
    pub scan_completeness: ScanCompleteness,
    pub observed_at: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AccountObservation {
    pub id: String,
    pub account_id: String,
    pub run_id: Option<String>,
    pub field_name: String,
    pub field_value_json: Option<String>,
    pub source: String,
    pub authorization_scope: String,
    pub observation_state: ObservationState,
    pub scan_completeness: ScanCompleteness,
    pub freshness_policy: String,
    pub observed_at: String,
    pub last_checked_at: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CollectionJob {
    pub id: String,
    pub run_id: String,
    pub idempotency_key: String,
    pub job_type: String,
    pub payload_json: String,
    pub state: CollectionJobState,
    pub attempt_count: i64,
    pub max_attempts: i64,
    pub next_eligible_at: String,
    pub last_error_code: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorCapability {
    pub id: String,
    pub connector_id: String,
    pub version: String,
    pub capabilities_json: String,
    pub verified_at: String,
    pub source_doc_url: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub id: String,
    pub investigation_id: String,
    pub run_id: Option<String>,
    pub schema_version: String,
    pub source_reference: String,
    pub summary_json: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceItem {
    pub id: String,
    pub investigation_id: String,
    pub snapshot_id: Option<String>,
    pub item_type: String,
    pub content_hash: String,
    pub source_uri: Option<String>,
    pub custody_notes: Option<String>,
    pub observed_at: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AuditEvent {
    pub id: String,
    pub actor: String,
    pub action: String,
    pub target_type: String,
    pub target_id: String,
    pub details_json: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveRecord {
    pub id: String,
    pub investigation_id: String,
    pub file_path: String,
    pub format_version: String,
    pub checksum: String,
    pub manifest_json: String,
    pub restore_status: ArchiveRestoreStatus,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppSetting {
    pub key: String,
    pub value_json: String,
    pub updated_at: String,
}
