use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::domain::{Account, DiscoveredNeighbor, ScanCompleteness};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum DataCategory {
    ProfileFields,
    Relationships,
    PostsMedia,
    Comments,
    Stories,
    PrivateContent,
    UserImport,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CapabilitySupport {
    Supported,
    SupportedWithUserAuth,
    ResearchOnlyRestricted,
    Unsupported,
    UnknownNeedsConfirmation,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityEntry {
    pub category: DataCategory,
    pub support: CapabilitySupport,
    pub required_scopes: Vec<String>,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RateBudgetPolicy {
    pub max_requests_per_window: u32,
    pub window_seconds: u64,
    pub base_backoff_ms: u64,
    pub max_backoff_ms: u64,
    pub max_retries: u32,
}

impl Default for RateBudgetPolicy {
    fn default() -> Self {
        Self {
            max_requests_per_window: 60,
            window_seconds: 60,
            base_backoff_ms: 500,
            max_backoff_ms: 30_000,
            max_retries: 3,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorMetadata {
    pub connector_id: String,
    pub display_name: String,
    pub version: String,
    pub platform: String,
    pub verified_at: String,
    pub source_doc_url: String,
    pub is_synthetic: bool,
    pub capabilities: Vec<CapabilityEntry>,
    pub rate_limit_policy: RateBudgetPolicy,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AuthState {
    NotRequired,
    Authorized {
        scopes: Vec<String>,
        expires_at: Option<String>,
    },
    Expired,
    Missing,
    Revoked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryClass {
    Retryable,
    NonRetryableStopAuth,
    NonRetryableUnsupported,
    NonRetryableInvalidInput,
}

/// Safe connector error that never leaks tokens, cookies, or raw payloads.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ConnectorError {
    #[error("connector permission denied for scope: {scope}")]
    PermissionDenied { scope: String },

    #[error("connector authorization expired")]
    AuthorizationExpired,

    #[error("data category is not supported by this connector")]
    UnsupportedCategory { category: DataCategory },

    #[error("connector rate limit reached")]
    RateLimited { retry_after_ms: Option<u64> },

    #[error("connector transient failure: {code}")]
    TransientFailure { code: &'static str },

    #[error("invalid import data: {reason}")]
    InvalidImportData { reason: &'static str },
}

impl ConnectorError {
    pub fn retry_class(&self) -> RetryClass {
        match self {
            Self::PermissionDenied { .. } | Self::AuthorizationExpired => {
                RetryClass::NonRetryableStopAuth
            }
            Self::UnsupportedCategory { .. } => RetryClass::NonRetryableUnsupported,
            Self::RateLimited { .. } | Self::TransientFailure { .. } => RetryClass::Retryable,
            Self::InvalidImportData { .. } => RetryClass::NonRetryableInvalidInput,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectorPage {
    pub neighbors: Vec<DiscoveredNeighbor>,
    pub next_cursor: Option<String>,
    pub authorization_scope: String,
    pub completeness: ScanCompleteness,
    pub provenance_source: String,
    pub observed_at: String,
}

/// Modular adapter contract for all compliant data sources.
pub trait Connector: Send + Sync {
    fn metadata(&self) -> &ConnectorMetadata;
    fn auth_state(&self) -> AuthState;
    fn fetch_relationship_page(
        &self,
        account: &Account,
        requested_fields: &[String],
        cursor: Option<&str>,
    ) -> Result<ConnectorPage, ConnectorError>;
}
