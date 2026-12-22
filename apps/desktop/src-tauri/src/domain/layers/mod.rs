pub mod engine;
pub mod freshness;
pub mod intelligence;
pub mod pathfinder;
pub mod report;
pub mod scorer;

pub use engine::*;
pub use freshness::*;
pub use intelligence::*;
pub use pathfinder::*;
pub use report::*;
pub use scorer::*;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::domain::entities::{Account, Relationship, RelationshipObservation};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum InvestigationSide {
    Target,
    Investigator,
}

impl InvestigationSide {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Target => "target",
            Self::Investigator => "investigator",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "target" => Some(Self::Target),
            "investigator" => Some(Self::Investigator),
            _ => None,
        }
    }

    pub fn opposite(self) -> Self {
        match self {
            Self::Target => Self::Investigator,
            Self::Investigator => Self::Target,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum ExpansionStatus {
    Discovered,
    Queued,
    Analyzing,
    Expanded,
    PartiallyExpanded,
    Failed,
    Restricted,
}

impl ExpansionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Discovered => "discovered",
            Self::Queued => "queued",
            Self::Analyzing => "analyzing",
            Self::Expanded => "expanded",
            Self::PartiallyExpanded => "partial",
            Self::Failed => "failed",
            Self::Restricted => "restricted",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "discovered" => Some(Self::Discovered),
            "queued" => Some(Self::Queued),
            "analyzing" => Some(Self::Analyzing),
            "expanded" => Some(Self::Expanded),
            "partial" | "partially_expanded" => Some(Self::PartiallyExpanded),
            "failed" => Some(Self::Failed),
            "restricted" => Some(Self::Restricted),
            _ => None,
        }
    }

    pub fn is_expandable(self) -> bool {
        matches!(self, Self::Discovered | Self::Queued | Self::PartiallyExpanded)
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum PathKind {
    Directed,
    UndirectedProximity,
}

impl PathKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Directed => "directed",
            Self::UndirectedProximity => "undirected_proximity",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "directed" => Some(Self::Directed),
            "undirected_proximity" => Some(Self::UndirectedProximity),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum PathVerificationStatus {
    VerifiedCurrent,
    StaleEvidence,
    PartialEvidence,
}

impl PathVerificationStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VerifiedCurrent => "verified_current",
            Self::StaleEvidence => "stale_evidence",
            Self::PartialEvidence => "partial_evidence",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "verified_current" => Some(Self::VerifiedCurrent),
            "stale_evidence" => Some(Self::StaleEvidence),
            "partial_evidence" => Some(Self::PartialEvidence),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum InvestigationMode {
    Manual,
    Assisted,
}

impl InvestigationMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Assisted => "assisted",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "manual" => Some(Self::Manual),
            "assisted" => Some(Self::Assisted),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InvestigationIdentity {
    pub id: String,
    pub investigation_id: String,
    pub role: InvestigationSide,
    pub account_id: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AccountSideState {
    pub id: String,
    pub investigation_id: String,
    pub account_id: String,
    pub side: InvestigationSide,
    pub min_depth: i64,
    pub expansion_status: ExpansionStatus,
    pub analytical_score: i64,
    pub analytical_reasons: Vec<String>,
    pub last_error_code: Option<String>,
    pub discovered_at: String,
    pub expanded_at: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveryProvenance {
    pub id: String,
    pub investigation_id: String,
    pub provenance_key: String,
    pub account_id: String,
    pub side: InvestigationSide,
    pub parent_account_id: Option<String>,
    pub relationship_id: Option<String>,
    pub layer_depth: i64,
    pub source: String,
    pub observed_at: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PathEdgeEvidence {
    pub relationship_id: String,
    pub source_account_id: String,
    pub target_account_id: String,
    pub relationship_type: String,
    pub traversal_dir: String,
    pub freshness: freshness::FreshnessState,
    pub observed_at: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionPath {
    pub id: String,
    pub investigation_id: String,
    pub path_kind: PathKind,
    pub path_hash: String,
    pub hop_count: i64,
    pub nodes: Vec<String>,
    pub edges: Vec<PathEdgeEvidence>,
    pub verification_status: PathVerificationStatus,
    pub discovered_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IndependentPathGroup {
    pub id: String,
    pub investigation_id: String,
    pub path_kind: PathKind,
    pub group_rank: i64,
    pub path_count: i64,
    pub path_ids: Vec<String>,
    pub computed_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AccountAnnotation {
    pub id: String,
    pub investigation_id: String,
    pub account_id: String,
    pub note: Option<String>,
    pub tags: Vec<String>,
    pub user_priority: i64,
    pub is_excluded: bool,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InvestigationBudget {
    pub investigation_id: String,
    pub max_target_depth: i64,
    pub max_investigator_depth: i64,
    pub max_accounts: i64,
    pub max_expansions: i64,
    pub max_requests: i64,
    pub desired_path_count: i64,
    pub stop_on_first_path: bool,
    pub mode: InvestigationMode,
    pub updated_at: String,
}

impl InvestigationBudget {
    pub fn default_for(investigation_id: impl Into<String>, updated_at: impl Into<String>) -> Self {
        Self {
            investigation_id: investigation_id.into(),
            max_target_depth: 3,
            max_investigator_depth: 3,
            max_accounts: 500,
            max_expansions: 50,
            max_requests: 200,
            desired_path_count: 3,
            stop_on_first_path: false,
            mode: InvestigationMode::Assisted,
            updated_at: updated_at.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RelationshipWithFreshness {
    pub relationship: Relationship,
    pub latest_observation: Option<RelationshipObservation>,
    pub freshness: freshness::FreshnessState,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AccountIntelligenceDossier {
    pub account: Account,
    pub target_side_state: Option<AccountSideState>,
    pub investigator_side_state: Option<AccountSideState>,
    pub provenance_records: Vec<DiscoveryProvenance>,
    pub relationships: Vec<RelationshipWithFreshness>,
    pub appearances_in_investigations: Vec<String>,
    pub annotation: Option<AccountAnnotation>,
    pub connecting_paths: Vec<ConnectionPath>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LayersDashboardDto {
    pub investigation_id: String,
    pub identities: Vec<InvestigationIdentity>,
    pub budget: InvestigationBudget,
    pub target_side_states: Vec<AccountSideState>,
    pub investigator_side_states: Vec<AccountSideState>,
    pub directed_paths: Vec<ConnectionPath>,
    pub proximity_paths: Vec<ConnectionPath>,
    pub independent_groups: Vec<IndependentPathGroup>,
    pub total_discovered_accounts: i64,
    pub total_relationships: usize,
    pub max_target_depth_reached: i64,
    pub max_investigator_depth_reached: i64,
    pub pending_count: usize,
    pub expanded_count: usize,
    /// account id -> @handle, so screens never show internal ids.
    pub handles: std::collections::HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OfficialExportFileInput {
    pub file_name: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OfficialExportIngestSummary {
    pub platform: String,
    pub records_ingested: usize,
    pub warnings: Vec<String>,
    pub new_directed_paths: usize,
    pub new_proximity_paths: usize,
}

/// Deterministic SHA-256 key preventing NULL-duplicate rows in `discovery_provenance`.
pub fn deterministic_provenance_key(
    account_id: &str,
    side: InvestigationSide,
    parent_account_id: Option<&str>,
    relationship_id: Option<&str>,
    layer_depth: i64,
    source: &str,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(account_id.as_bytes());
    hasher.update(b"|");
    hasher.update(side.as_str().as_bytes());
    hasher.update(b"|");
    hasher.update(parent_account_id.unwrap_or("<root>").as_bytes());
    hasher.update(b"|");
    hasher.update(relationship_id.unwrap_or("<none>").as_bytes());
    hasher.update(b"|");
    hasher.update(layer_depth.to_string().as_bytes());
    hasher.update(b"|");
    hasher.update(source.trim().to_ascii_lowercase().as_bytes());
    hex_digest(&hasher.finalize())
}

/// Deterministic SHA-256 hash of a path's node sequence and edge directions.
pub fn compute_path_hash(path_kind: PathKind, nodes: &[String], edges: &[PathEdgeEvidence]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(path_kind.as_str().as_bytes());
    hasher.update(b"|");
    for n in nodes {
        hasher.update(n.as_bytes());
        hasher.update(b"->");
    }
    hasher.update(b"|");
    for e in edges {
        hasher.update(e.relationship_id.as_bytes());
        hasher.update(b":");
        hasher.update(e.traversal_dir.as_bytes());
        hasher.update(b";");
    }
    hex_digest(&hasher.finalize())
}

fn hex_digest(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}
