use std::time::Duration;

use reqwest::blocking::Client;
use reqwest::StatusCode;
use serde_json::Value;

use crate::domain::discovery::{
    DiscoveredNeighbor, DiscoverySource, NeighborPage, NeighborPageResult,
};
use crate::domain::entities::{Account, RelationshipDirection, ScanCompleteness};
use crate::domain::error::DomainError;
use crate::infrastructure::connectors::live_provider::{
    AccountProfileSnapshot, PlatformAccountSearchResult,
};

pub const DEFAULT_LAMATOK_BASE_URL: &str = "https://api.lamatok.com";

pub struct LamaTokConnector {
    base_url: String,
    api_key: String,
    client: Client,
    max_pages_per_side: usize,
}

impl LamaTokConnector {
    pub fn new(api_key: impl Into<String>) -> Result<Self, DomainError> {
        Self::with_base_url(DEFAULT_LAMATOK_BASE_URL, api_key)
    }

    pub fn with_base_url(
        base_url: impl Into<String>,
        api_key: impl Into<String>,
    ) -> Result<Self, DomainError> {
        let client = Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|_| DomainError::StorageFailure)?;
        Ok(Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            api_key: api_key.into(),
            client,
            max_pages_per_side: 2,
        })
    }

    fn get_json(&self, path: &str, query: &[(&str, &str)]) -> Result<(StatusCode, Value), DomainError> {
        let url = format!("{}{}", self.base_url, path);
        let resp = self
            .client
            .get(&url)
            .header("x-access-key", &self.api_key)
            .header("accept", "application/json")
            .query(query)
            .send()
            .map_err(|_| DomainError::StorageFailure)?;
        let status = resp.status();
        let val = resp.json::<Value>().unwrap_or(Value::Null);
        Ok((status, val))
    }

    pub fn search_users(&self, query: &str) -> Result<Vec<PlatformAccountSearchResult>, DomainError> {
        let trimmed = query.trim().trim_start_matches('@');
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }
        let (status, val) = self.get_json("/v1/search/users", &[("keyword", trimmed)])?;
        if !status.is_success() {
            return Err(DomainError::InvalidInput {
                reason: "LamaTok user search failed",
            });
        }
        let arr = extract_tiktok_users(&val);
        Ok(arr.into_iter().filter_map(parse_tiktok_user).collect())
    }

    pub fn fetch_profile(
        &self,
        username: &str,
        now_rfc3339: &str,
    ) -> Result<AccountProfileSnapshot, DomainError> {
        let clean = username.trim().trim_start_matches('@');
        if clean.is_empty() {
            return Err(DomainError::InvalidInput {
                reason: "username must not be empty",
            });
        }
        let (status, val) = self.get_json("/v1/user/by/username", &[("username", clean)])?;
        if status == StatusCode::NOT_FOUND {
            return Err(DomainError::NotFound);
        }
        if !status.is_success() {
            return Err(DomainError::InvalidInput {
                reason: "LamaTok profile lookup failed",
            });
        }
        let user_node = val
            .get("userInfo")
            .and_then(|u| u.get("user"))
            .or_else(|| val.get("user"))
            .unwrap_or(&val);
        let stats_node = val
            .get("userInfo")
            .and_then(|u| u.get("stats"))
            .or_else(|| val.get("stats"))
            .unwrap_or(&val);

        let parsed = parse_tiktok_user(user_node.clone()).ok_or(DomainError::NotFound)?;

        Ok(AccountProfileSnapshot {
            platform: "tiktok".to_string(),
            platform_account_id: parsed.platform_account_id,
            username: parsed.username,
            display_name: parsed.display_name,
            biography: str_field(user_node, &["signature", "bio", "biography"]),
            avatar_url: parsed.avatar_url,
            is_private: parsed.is_private,
            is_verified: parsed.is_verified,
            followers_count: parsed
                .followers_count
                .or_else(|| i64_field(stats_node, &["followerCount", "follower_count"])),
            following_count: parsed
                .following_count
                .or_else(|| i64_field(stats_node, &["followingCount", "following_count"])),
            media_count: i64_field(stats_node, &["videoCount", "video_count"]),
            likes_count: i64_field(stats_node, &["heartCount", "heart", "diggCount"]),
            reposts_count: None,
            data_source: Some("lamatok".to_string()),
            is_partial: false,
            has_active_stories: false,
            stories: Vec::new(),
            observed_at: now_rfc3339.to_string(),
        })
    }

    fn fetch_edge_list(
        &self,
        endpoint: &str,
        username: &str,
        relationship_type: &str,
    ) -> Result<Vec<DiscoveredNeighbor>, NeighborPageResult> {
        let mut collected = Vec::new();
        let mut cursor: Option<String> = None;

        for _ in 0..self.max_pages_per_side {
            let mut query_params = vec![("username", username.to_string())];
            if let Some(c) = &cursor {
                query_params.push(("cursor", c.clone()));
            }
            let refs: Vec<(&str, &str)> = query_params
                .iter()
                .map(|(k, v)| (*k, v.as_str()))
                .collect();

            let Ok((status, val)) = self.get_json(endpoint, &refs) else {
                return Err(NeighborPageResult::TransientFailure {
                    error_code: "network_error",
                });
            };

            if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
                return Err(NeighborPageResult::NotAuthorized {
                    authorization_scope: "lamatok_restricted".to_string(),
                    reason: "not_authorized",
                });
            }
            if status == StatusCode::TOO_MANY_REQUESTS {
                return Err(NeighborPageResult::TransientFailure {
                    error_code: "rate_limited",
                });
            }
            if !status.is_success() {
                return Err(NeighborPageResult::TransientFailure {
                    error_code: "upstream_error",
                });
            }

            for u in extract_tiktok_users(&val) {
                if let Some(parsed) = parse_tiktok_user(u) {
                    collected.push(DiscoveredNeighbor {
                        platform: "tiktok".to_string(),
                        platform_account_id: parsed.platform_account_id,
                        primary_handle: Some(parsed.username),
                        display_name: parsed.display_name,
                        relationship_type: relationship_type.to_string(),
                        direction: RelationshipDirection::Directed,
                    });
                }
            }

            let next = str_field(&val, &["cursor", "next_cursor"]);
            let has_more = val
                .get("hasMore")
                .or_else(|| val.get("has_more"))
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            if has_more && let Some(nc) = next.filter(|s| !s.is_empty()) {
                cursor = Some(nc);
                continue;
            }
            break;
        }

        Ok(collected)
    }
}

impl DiscoverySource for LamaTokConnector {
    fn source_id(&self) -> &str {
        "lamatok_tiktok"
    }

    fn fetch_neighbors(
        &self,
        account: &Account,
        _requested_fields: &[String],
        _cursor: Option<&str>,
    ) -> NeighborPageResult {
        let Some(handle) = account.primary_handle.as_deref() else {
            return NeighborPageResult::Unavailable {
                reason: "missing_handle",
            };
        };

        let mut neighbors =
            match self.fetch_edge_list("/v1/user/following/by/username", handle, "follows") {
                Ok(list) => list,
                Err(early) => return early,
            };

        match self.fetch_edge_list("/v1/user/followers/by/username", handle, "followed_by") {
            Ok(list) => neighbors.extend(list),
            Err(early) => {
                if neighbors.is_empty() {
                    return early;
                }
                return NeighborPageResult::Page(NeighborPage {
                    neighbors,
                    next_cursor: None,
                    authorization_scope: "lamatok_public".to_string(),
                    completeness: ScanCompleteness::Partial,
                });
            }
        }

        NeighborPageResult::Page(NeighborPage {
            neighbors,
            next_cursor: None,
            authorization_scope: "lamatok_public".to_string(),
            completeness: ScanCompleteness::Complete,
        })
    }
}

fn extract_tiktok_users(val: &Value) -> Vec<Value> {
    if let Some(arr) = val.as_array() {
        return arr.clone();
    }
    for key in ["userList", "user_list", "users", "items", "data"] {
        if let Some(arr) = val.get(key).and_then(|v| v.as_array()) {
            return arr
                .iter()
                .map(|entry| entry.get("user").cloned().unwrap_or_else(|| entry.clone()))
                .collect();
        }
    }
    Vec::new()
}

fn parse_tiktok_user(obj: Value) -> Option<PlatformAccountSearchResult> {
    let username = str_field(&obj, &["uniqueId", "unique_id", "username", "handle"])?;
    Some(PlatformAccountSearchResult {
        platform: "tiktok".to_string(),
        platform_account_id: str_field(&obj, &["id", "uid", "secUid", "sec_uid"]),
        username,
        display_name: str_field(&obj, &["nickname", "display_name", "name"]),
        avatar_url: str_field(
            &obj,
            &["avatarLarger", "avatarMedium", "avatarThumb", "avatar_url"],
        ),
        is_private: bool_field(&obj, &["privateAccount", "is_private"]),
        is_verified: bool_field(&obj, &["verified", "is_verified"]),
        followers_count: i64_field(&obj, &["followerCount", "follower_count"]),
        following_count: i64_field(&obj, &["followingCount", "following_count"]),
    })
}

fn str_field(v: &Value, keys: &[&str]) -> Option<String> {
    for k in keys {
        if let Some(val) = v.get(*k) {
            if let Some(s) = val.as_str() {
                let t = s.trim();
                if !t.is_empty() {
                    return Some(t.to_string());
                }
            } else if let Some(n) = val.as_i64() {
                return Some(n.to_string());
            } else if let Some(n) = val.as_u64() {
                return Some(n.to_string());
            }
        }
    }
    None
}

fn i64_field(v: &Value, keys: &[&str]) -> Option<i64> {
    for k in keys {
        if let Some(n) = v.get(*k).and_then(|x| x.as_i64()) {
            return Some(n);
        }
    }
    None
}

fn bool_field(v: &Value, keys: &[&str]) -> bool {
    for k in keys {
        if let Some(b) = v.get(*k).and_then(|x| x.as_bool()) {
            return b;
        }
    }
    false
}
