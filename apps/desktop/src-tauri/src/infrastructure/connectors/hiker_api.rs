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
    AccountProfileSnapshot, PlatformAccountSearchResult, StoryPreviewItem,
};

pub const DEFAULT_HIKERAPI_BASE_URL: &str = "https://api.hikerapi.com";

pub struct HikerApiConnector {
    base_url: String,
    api_key: String,
    client: Client,
    max_pages_per_side: usize,
}

impl HikerApiConnector {
    pub fn new(api_key: impl Into<String>) -> Result<Self, DomainError> {
        Self::with_base_url(DEFAULT_HIKERAPI_BASE_URL, api_key)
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
        let val = resp
            .json::<Value>()
            .unwrap_or(Value::Null);
        Ok((status, val))
    }

    pub fn search_users(&self, query: &str) -> Result<Vec<PlatformAccountSearchResult>, DomainError> {
        let trimmed = query.trim().trim_start_matches('@');
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }
        let (status, val) = self.get_json("/v1/user/search", &[("query", trimmed)])?;
        if !status.is_success() {
            return Err(DomainError::InvalidInput {
                reason: "HikerAPI user search failed",
            });
        }
        let arr = extract_user_array(&val);
        Ok(arr.into_iter().filter_map(parse_hiker_search_user).collect())
    }

    pub fn fetch_profile_and_stories(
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
        let (status, val) = self.get_json("/v2/user/by/username", &[("username", clean)])?;
        if status == StatusCode::NOT_FOUND {
            return Err(DomainError::NotFound);
        }
        if !status.is_success() {
            return Err(DomainError::InvalidInput {
                reason: "HikerAPI profile lookup failed",
            });
        }
        let user_obj = val.get("user").unwrap_or(&val);
        let parsed = parse_hiker_search_user(user_obj.clone()).ok_or(DomainError::NotFound)?;

        let mut stories = Vec::new();
        if !parsed.is_private
            && let Some(uid) = parsed.platform_account_id.as_deref()
            && let Ok((st_code, st_val)) = self.get_json("/v2/user/stories", &[("user_id", uid)])
            && st_code.is_success()
        {
            stories = parse_hiker_stories(&st_val);
        }

        Ok(AccountProfileSnapshot {
            platform: "instagram".to_string(),
            platform_account_id: parsed.platform_account_id,
            username: parsed.username,
            display_name: parsed.display_name,
            biography: str_field(user_obj, &["biography", "bio"]),
            avatar_url: parsed.avatar_url,
            is_private: parsed.is_private,
            is_verified: parsed.is_verified,
            followers_count: parsed.followers_count,
            following_count: parsed.following_count,
            media_count: i64_field(user_obj, &["media_count", "edge_owner_to_timeline_media_count"]),
            likes_count: None,
            reposts_count: None,
            data_source: Some("hikerapi".to_string()),
            is_partial: false,
            has_active_stories: !stories.is_empty(),
            stories,
            observed_at: now_rfc3339.to_string(),
        })
    }

    fn fetch_edge_list(
        &self,
        endpoint: &str,
        user_id: &str,
        relationship_type: &str,
    ) -> Result<Vec<DiscoveredNeighbor>, NeighborPageResult> {
        let mut collected = Vec::new();
        let mut page_cursor: Option<String> = None;

        for _ in 0..self.max_pages_per_side {
            let mut query_params = vec![("user_id", user_id.to_string())];
            if let Some(c) = &page_cursor {
                query_params.push(("end_cursor", c.clone()));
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
                    authorization_scope: "hikerapi_restricted".to_string(),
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

            let users = extract_user_array(&val);
            for u in users {
                if let Some(parsed) = parse_hiker_search_user(u) {
                    collected.push(DiscoveredNeighbor {
                        platform: "instagram".to_string(),
                        platform_account_id: parsed.platform_account_id,
                        primary_handle: Some(parsed.username),
                        display_name: parsed.display_name,
                        relationship_type: relationship_type.to_string(),
                        direction: RelationshipDirection::Directed,
                    });
                }
            }

            let next = str_field(&val, &["next_page_id", "next_cursor", "end_cursor"]);
            if let Some(nc) = next.filter(|s| !s.is_empty()) {
                page_cursor = Some(nc);
            } else {
                break;
            }
        }

        Ok(collected)
    }
}

impl DiscoverySource for HikerApiConnector {
    fn source_id(&self) -> &str {
        "hikerapi_instagram"
    }

    fn fetch_neighbors(
        &self,
        account: &Account,
        _requested_fields: &[String],
        _cursor: Option<&str>,
    ) -> NeighborPageResult {
        let mut user_id = account.platform_account_id.clone();
        if user_id.is_none() {
            let Some(handle) = account.primary_handle.as_deref() else {
                return NeighborPageResult::Unavailable {
                    reason: "missing_handle",
                };
            };
            let Ok((status, val)) = self.get_json("/v2/user/by/username", &[("username", handle)])
            else {
                return NeighborPageResult::TransientFailure {
                    error_code: "network_error",
                };
            };
            if status == StatusCode::TOO_MANY_REQUESTS {
                return NeighborPageResult::TransientFailure {
                    error_code: "rate_limited",
                };
            }
            if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
                return NeighborPageResult::NotAuthorized {
                    authorization_scope: "hikerapi_restricted".to_string(),
                    reason: "not_authorized",
                };
            }
            if !status.is_success() {
                return NeighborPageResult::Unavailable {
                    reason: "profile_unavailable",
                };
            }
            let user_obj = val.get("user").unwrap_or(&val);
            if bool_field(user_obj, &["is_private"]) {
                return NeighborPageResult::NotAuthorized {
                    authorization_scope: "private_account".to_string(),
                    reason: "private_account",
                };
            }
            user_id = str_field(user_obj, &["pk", "id", "user_id"]);
        }

        let Some(uid) = user_id else {
            return NeighborPageResult::Unavailable {
                reason: "missing_user_id",
            };
        };

        let mut neighbors = match self.fetch_edge_list("/g2/user/following", &uid, "follows") {
            Ok(list) => list,
            Err(early) => return early,
        };

        match self.fetch_edge_list("/g2/user/followers", &uid, "followed_by") {
            Ok(list) => neighbors.extend(list),
            Err(early) => {
                if neighbors.is_empty() {
                    return early;
                }
                return NeighborPageResult::Page(NeighborPage {
                    neighbors,
                    next_cursor: None,
                    authorization_scope: "hikerapi_public".to_string(),
                    completeness: ScanCompleteness::Partial,
                });
            }
        }

        NeighborPageResult::Page(NeighborPage {
            neighbors,
            next_cursor: None,
            authorization_scope: "hikerapi_public".to_string(),
            completeness: ScanCompleteness::Complete,
        })
    }
}

fn extract_user_array(val: &Value) -> Vec<Value> {
    if let Some(arr) = val.as_array() {
        return arr.clone();
    }
    for key in ["users", "items", "data", "response"] {
        if let Some(arr) = val.get(key).and_then(|v| v.as_array()) {
            return arr.clone();
        }
        if let Some(inner) = val.get(key).and_then(|v| v.get("users")).and_then(|u| u.as_array())
        {
            return inner.clone();
        }
    }
    Vec::new()
}

fn parse_hiker_search_user(obj: Value) -> Option<PlatformAccountSearchResult> {
    let username = str_field(&obj, &["username", "handle"])?;
    Some(PlatformAccountSearchResult {
        platform: "instagram".to_string(),
        platform_account_id: str_field(&obj, &["pk", "id", "user_id"]),
        username,
        display_name: str_field(&obj, &["full_name", "display_name", "name"]),
        avatar_url: str_field(&obj, &["profile_pic_url", "profile_pic_url_hd", "avatar_url"]),
        is_private: bool_field(&obj, &["is_private"]),
        is_verified: bool_field(&obj, &["is_verified"]),
        followers_count: i64_field(&obj, &["follower_count", "followers_count"]),
        following_count: i64_field(&obj, &["following_count"]),
    })
}

fn parse_hiker_stories(val: &Value) -> Vec<StoryPreviewItem> {
    let arr = val
        .as_array()
        .or_else(|| val.get("items").and_then(|v| v.as_array()))
        .or_else(|| val.get("stories").and_then(|v| v.as_array()))
        .cloned()
        .unwrap_or_default();

    arr.into_iter()
        .filter_map(|item| {
            let id = str_field(&item, &["pk", "id"])?;
            let media_type_num = item.get("media_type").and_then(|v| v.as_i64()).unwrap_or(1);
            let media_type = if media_type_num == 2 {
                "video".to_string()
            } else {
                "image".to_string()
            };
            let thumbnail_url = str_field(&item, &["thumbnail_url"])
                .or_else(|| {
                    item.get("image_versions2")
                        .and_then(|iv| iv.get("candidates"))
                        .and_then(|c| c.as_array())
                        .and_then(|a| a.first())
                        .and_then(|f| str_field(f, &["url"]))
                });
            let media_url = str_field(&item, &["video_url"]).or_else(|| thumbnail_url.clone());
            let taken_at = str_field(&item, &["taken_at_ts", "taken_at"]);
            Some(StoryPreviewItem {
                id,
                media_type,
                thumbnail_url,
                media_url,
                taken_at,
            })
        })
        .collect()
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
