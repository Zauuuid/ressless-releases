use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::domain::error::DomainError;
use crate::domain::repositories::AccountRepository;
use crate::infrastructure::database::Database;
use crate::infrastructure::security::SecretStore;

pub const SECRET_KEY_HIKERAPI: &str = "hikerapi_access_key";
pub const SECRET_KEY_LAMATOK: &str = "lamatok_access_key";
pub const SECRET_KEY_APIFY: &str = "apify_api_token";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProviderApiKeyStatusDto {
    pub hikerapi_configured: bool,
    pub lamatok_configured: bool,
    pub apify_configured: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PlatformAccountSearchResult {
    pub platform: String,
    pub platform_account_id: Option<String>,
    pub username: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub is_private: bool,
    pub is_verified: bool,
    pub followers_count: Option<i64>,
    pub following_count: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StoryPreviewItem {
    pub id: String,
    pub media_type: String,
    pub thumbnail_url: Option<String>,
    pub media_url: Option<String>,
    pub taken_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AccountProfileSnapshot {
    pub platform: String,
    pub platform_account_id: Option<String>,
    pub username: String,
    pub display_name: Option<String>,
    pub biography: Option<String>,
    pub avatar_url: Option<String>,
    pub is_private: bool,
    pub is_verified: bool,
    pub followers_count: Option<i64>,
    pub following_count: Option<i64>,
    pub media_count: Option<i64>,
    #[serde(default)]
    pub likes_count: Option<i64>,
    #[serde(default)]
    pub reposts_count: Option<i64>,
    #[serde(default)]
    pub data_source: Option<String>,
    #[serde(default)]
    pub is_partial: bool,
    pub has_active_stories: bool,
    pub stories: Vec<StoryPreviewItem>,
    pub observed_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BucketAccountItem {
    pub account_id: String,
    pub platform: String,
    pub handle: String,
    pub display_name: Option<String>,
    pub relationship_type: String,
    pub last_seen_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RelationshipBucketsDto {
    pub root_account_id: String,
    pub following: Vec<BucketAccountItem>,
    pub followers: Vec<BucketAccountItem>,
    pub mutual: Vec<BucketAccountItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LiveExpansionReportDto {
    pub platform: String,
    pub expansions_performed: i64,
    pub requests_used: i64,
    pub directed_paths_found: usize,
    pub proximity_paths_found: usize,
    pub stop_reason: String,
}

pub fn secret_key_for_provider(provider: &str) -> Result<&'static str, DomainError> {
    match provider.trim().to_ascii_lowercase().as_str() {
        "hikerapi" | "instagram" => Ok(SECRET_KEY_HIKERAPI),
        "lamatok" | "tiktok" => Ok(SECRET_KEY_LAMATOK),
        "apify" => Ok(SECRET_KEY_APIFY),
        _ => Err(DomainError::InvalidInput {
            reason: "unsupported API provider",
        }),
    }
}

pub fn set_provider_key(
    store: &dyn SecretStore,
    provider: &str,
    api_key: &str,
) -> Result<ProviderApiKeyStatusDto, DomainError> {
    let key_name = secret_key_for_provider(provider)?;
    let trimmed = api_key.trim();
    if trimmed.is_empty() {
        return Err(DomainError::InvalidInput {
            reason: "API key must not be empty",
        });
    }
    store.set_secret(key_name, trimmed)?;
    get_provider_key_status(store)
}

pub fn delete_provider_key(
    store: &dyn SecretStore,
    provider: &str,
) -> Result<ProviderApiKeyStatusDto, DomainError> {
    let key_name = secret_key_for_provider(provider)?;
    let _ = store.delete_secret(key_name)?;
    get_provider_key_status(store)
}

pub fn get_provider_key_status(store: &dyn SecretStore) -> Result<ProviderApiKeyStatusDto, DomainError> {
    let hikerapi_configured = store
        .get_secret(SECRET_KEY_HIKERAPI)?
        .is_some_and(|v| !v.trim().is_empty());
    let lamatok_configured = store
        .get_secret(SECRET_KEY_LAMATOK)?
        .is_some_and(|v| !v.trim().is_empty());
    let apify_configured = store
        .get_secret(SECRET_KEY_APIFY)?
        .is_some_and(|v| !v.trim().is_empty());
    Ok(ProviderApiKeyStatusDto {
        hikerapi_configured,
        lamatok_configured,
        apify_configured,
    })
}

pub fn has_provider_key(store: &dyn SecretStore, provider: &str) -> bool {
    let Ok(key_name) = secret_key_for_provider(provider) else {
        return false;
    };
    store
        .get_secret(key_name)
        .ok()
        .flatten()
        .is_some_and(|v| !v.trim().is_empty())
}

pub fn require_provider_key(store: &dyn SecretStore, provider: &str) -> Result<String, DomainError> {
    let key_name = secret_key_for_provider(provider)?;
    match store.get_secret(key_name)? {
        Some(val) if !val.trim().is_empty() => Ok(val),
        _ => Err(DomainError::InvalidInput {
            reason: "provider API key is not configured",
        }),
    }
}

/// Groups directed relationships around `root_account_id` into:
/// - `following`: accounts that `root_account_id` follows (`source == root`)
/// - `followers`: accounts that follow `root_account_id` (`target == root`)
/// - `mutual`: accounts present in both `following` and `followers`
pub fn build_relationship_buckets(
    db: &Database,
    root_account_id: &str,
) -> Result<RelationshipBucketsDto, DomainError> {
    let rels = db.list_relationships_involving_accounts(&[root_account_id.to_string()])?;

    let mut following_map: HashMap<String, (String, Option<String>)> = HashMap::new();
    let mut followers_map: HashMap<String, (String, Option<String>)> = HashMap::new();

    for r in rels {
        if r.source_account_id == root_account_id && r.target_account_id != root_account_id {
            following_map
                .entry(r.target_account_id)
                .or_insert((r.relationship_type, r.last_seen_at));
        } else if r.target_account_id == root_account_id && r.source_account_id != root_account_id {
            followers_map
                .entry(r.source_account_id)
                .or_insert((r.relationship_type, r.last_seen_at));
        }
    }

    let mutual_ids: HashSet<String> = following_map
        .keys()
        .filter(|id| followers_map.contains_key(*id))
        .cloned()
        .collect();

    let mut following = Vec::new();
    for (acc_id, (rel_type, last_seen)) in &following_map {
        if let Some(acc) = db.get_account(acc_id)? {
            following.push(BucketAccountItem {
                account_id: acc.id,
                platform: acc.platform,
                handle: acc
                    .primary_handle
                    .or(acc.display_name)
                    .unwrap_or_else(|| acc_id.clone()),
                display_name: None,
                relationship_type: rel_type.clone(),
                last_seen_at: last_seen.clone(),
            });
        }
    }

    let mut followers = Vec::new();
    for (acc_id, (rel_type, last_seen)) in &followers_map {
        if let Some(acc) = db.get_account(acc_id)? {
            followers.push(BucketAccountItem {
                account_id: acc.id.clone(),
                platform: acc.platform.clone(),
                handle: acc
                    .primary_handle
                    .clone()
                    .or_else(|| acc.display_name.clone())
                    .unwrap_or_else(|| acc_id.clone()),
                display_name: acc.display_name,
                relationship_type: rel_type.clone(),
                last_seen_at: last_seen.clone(),
            });
        }
    }

    let mut mutual = Vec::new();
    for acc_id in &mutual_ids {
        if let Some(acc) = db.get_account(acc_id)? {
            let last_seen = following_map
                .get(acc_id)
                .and_then(|(_, ls)| ls.clone())
                .or_else(|| followers_map.get(acc_id).and_then(|(_, ls)| ls.clone()));
            mutual.push(BucketAccountItem {
                account_id: acc.id.clone(),
                platform: acc.platform.clone(),
                handle: acc
                    .primary_handle
                    .clone()
                    .or_else(|| acc.display_name.clone())
                    .unwrap_or_else(|| acc_id.clone()),
                display_name: acc.display_name,
                relationship_type: "mutual".to_string(),
                last_seen_at: last_seen,
            });
        }
    }

    following.sort_by(|a, b| a.handle.cmp(&b.handle));
    followers.sort_by(|a, b| a.handle.cmp(&b.handle));
    mutual.sort_by(|a, b| a.handle.cmp(&b.handle));

    Ok(RelationshipBucketsDto {
        root_account_id: root_account_id.to_string(),
        following,
        followers,
        mutual,
    })
}
