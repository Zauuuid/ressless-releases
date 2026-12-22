use std::time::Duration;

use reqwest::StatusCode;
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::domain::discovery::{
    DiscoveredNeighbor, DiscoverySource, NeighborPage, NeighborPageResult,
};
use crate::domain::entities::{Account, RelationshipDirection, ScanCompleteness};
use crate::domain::error::DomainError;
use crate::infrastructure::connectors::live_provider::{
    AccountProfileSnapshot, PlatformAccountSearchResult, StoryPreviewItem,
};

const DEFAULT_APIFY_BASE_URL: &str = "https://api.apify.com";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ApifyQuotaSnapshotDto {
    pub monthly_usage_usd: f64,
    pub max_monthly_usage_usd: f64,
    pub remaining_usd: f64,
    pub monthly_compute_units: f64,
    pub max_monthly_compute_units: Option<f64>,
    pub cycle_start_at: Option<String>,
    pub cycle_end_at: Option<String>,
}

/// Each follower/following list is cut at this many accounts (keeps the cost predictable).
pub const APIFY_RESULTS_PER_LIST: usize = 25;

/// Official Apify API v2 connector supporting:
/// - `GET /v2/users/me/limits` for live quota & remaining USD
/// - `POST /v2/acts/:actorId/run-sync-get-dataset-items` with `Authorization: Bearer <token>`
///   for Instagram (`apify~instagram-profile-scraper`, `apify~instagram-followers-following-scraper`)
///   and TikTok (`clockworks~tiktok-profile-scraper`, `clockworks~tiktok-followers-scraper`).
pub struct ApifyConnector {
    base_url: String,
    api_token: String,
    platform: String,
    results_limit: usize,
    client: Client,
}

impl ApifyConnector {
    pub fn new(api_token: impl Into<String>, platform: impl Into<String>) -> Result<Self, DomainError> {
        Self::with_base_url(DEFAULT_APIFY_BASE_URL, api_token, platform)
    }

    pub fn with_base_url(
        base_url: impl Into<String>,
        api_token: impl Into<String>,
        platform: impl Into<String>,
    ) -> Result<Self, DomainError> {
        let token = api_token.into().trim().to_string();
        if token.is_empty() {
            return Err(DomainError::InvalidInput {
                reason: "Apify API token must not be empty",
            });
        }
        let client = Client::builder()
            .timeout(Duration::from_secs(120))
            .build()
            .map_err(|_| DomainError::InvalidInput {
                reason: "failed to build HTTP client",
            })?;

        Ok(Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            api_token: token,
            platform: platform.into().trim().to_ascii_lowercase(),
            results_limit: APIFY_RESULTS_PER_LIST,
            client,
        })
    }

    pub fn with_results_limit(mut self, limit: usize) -> Self {
        self.results_limit = limit.max(1);
        self
    }

    fn get_json(&self, path: &str) -> Result<(StatusCode, Value), DomainError> {
        let url = format!("{}{}", self.base_url, path);
        let resp = self
            .client
            .get(&url)
            .bearer_auth(&self.api_token)
            .send()
            .map_err(|_| DomainError::InvalidInput {
                reason: "Apify HTTP request failed",
            })?;
        let status = resp.status();
        let val = resp
            .json::<Value>()
            .unwrap_or_else(|_| Value::Object(Default::default()));
        Ok((status, val))
    }

    fn post_actor_sync(
        &self,
        actor_id: &str,
        timeout_secs: u64,
        input: Value,
    ) -> Result<(StatusCode, Value), DomainError> {
        let url = format!(
            "{}/v2/acts/{}/run-sync-get-dataset-items?timeout={}",
            self.base_url, actor_id, timeout_secs
        );
        let resp = self
            .client
            .post(&url)
            .bearer_auth(&self.api_token)
            .json(&input)
            .send()
            .map_err(|_| DomainError::InvalidInput {
                reason: "Apify HTTP request failed",
            })?;
        let status = resp.status();
        let val = resp
            .json::<Value>()
            .unwrap_or_else(|_| Value::Array(Vec::new()));
        Ok((status, val))
    }

    pub fn fetch_account_limits(&self) -> Result<ApifyQuotaSnapshotDto, DomainError> {
        let (status, val) = self.get_json("/v2/users/me/limits")?;
        if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            return Err(DomainError::InvalidInput {
                reason: "Apify token rejected by API (401/403)",
            });
        }
        if !status.is_success() {
            return Err(DomainError::InvalidInput {
                reason: "Apify API returned non-success status",
            });
        }

        let data = val.get("data").unwrap_or(&val);
        let limits = data.get("limits").unwrap_or(&Value::Null);
        let current = data.get("current").unwrap_or(&Value::Null);
        let cycle = data.get("monthlyUsageCycle").unwrap_or(&Value::Null);

        let monthly_usage_usd = f64_field(current, &["monthlyUsageUsd"]).unwrap_or(0.0);
        let max_monthly_usage_usd = f64_field(limits, &["maxMonthlyUsageUsd"]).unwrap_or(5.0);
        let remaining_usd = (max_monthly_usage_usd - monthly_usage_usd).max(0.0);

        Ok(ApifyQuotaSnapshotDto {
            monthly_usage_usd,
            max_monthly_usage_usd,
            remaining_usd,
            monthly_compute_units: f64_field(current, &["monthlyActorComputeUnits"])
                .unwrap_or(0.0),
            max_monthly_compute_units: f64_field(limits, &["maxMonthlyActorComputeUnits"]),
            cycle_start_at: str_field(cycle, &["startAt"]),
            cycle_end_at: str_field(cycle, &["endAt"]),
        })
    }

    pub fn search_users(&self, query: &str) -> Result<Vec<PlatformAccountSearchResult>, DomainError> {
        let clean = query.trim().trim_start_matches('@');
        if clean.is_empty() {
            return Ok(Vec::new());
        }

        let snap = self.fetch_profile(clean, "")?;
        Ok(vec![PlatformAccountSearchResult {
            platform: snap.platform,
            platform_account_id: snap.platform_account_id,
            username: snap.username,
            display_name: snap.display_name,
            avatar_url: snap.avatar_url,
            is_private: snap.is_private,
            is_verified: snap.is_verified,
            followers_count: snap.followers_count,
            following_count: snap.following_count,
        }])
    }

    pub fn fetch_profile(
        &self,
        username: &str,
        observed_at: &str,
    ) -> Result<AccountProfileSnapshot, DomainError> {
        let clean = username.trim().trim_start_matches('@');
        if clean.is_empty() {
            return Err(DomainError::InvalidInput {
                reason: "username must not be empty",
            });
        }

        let (actor_id, payload) = if self.platform == "tiktok" {
            (
                "clockworks~tiktok-profile-scraper",
                json!({
                    "profiles": [clean],
                    "resultsPerPage": 6
                }),
            )
        } else {
            (
                "apify~instagram-profile-scraper",
                json!({
                    "usernames": [clean]
                }),
            )
        };

        let (status, val) = self.post_actor_sync(actor_id, 90, payload)?;
        if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            return Err(DomainError::InvalidInput {
                reason: "Apify API token unauthorized",
            });
        }
        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(DomainError::InvalidInput {
                reason: "Apify rate limit reached (429)",
            });
        }
        if !status.is_success() {
            return Err(DomainError::InvalidInput {
                reason: "Apify API returned non-success status",
            });
        }

        let items = extract_dataset_items(&val);
        let first = items.first().cloned().ok_or(DomainError::NotFound)?;

        if self.platform == "tiktok" {
            let author = first
                .get("authorMeta")
                .or_else(|| first.get("user"))
                .or_else(|| first.get("author"))
                .unwrap_or(&first);
            let resolved = str_field(author, &["name", "uniqueId", "username"])
                .unwrap_or_else(|| clean.to_string());
            let mut repost_items_count: i64 = 0;
            let mut recent_videos: Vec<StoryPreviewItem> = Vec::new();
            for item in items.iter().take(6) {
                let is_repost = bool_field(item, &["isRepost", "reposted"]);
                if is_repost {
                    repost_items_count += 1;
                }
                let vid_id = str_field(item, &["id", "videoId"]);
                let video_meta = item.get("videoMeta").unwrap_or(&Value::Null);
                let covers = item.get("covers").unwrap_or(&Value::Null);
                let thumb = str_field(video_meta, &["coverUrl", "originalCoverUrl"])
                    .or_else(|| str_field(covers, &["default", "origin"]))
                    .or_else(|| str_field(item, &["coverUrl", "thumbnailUrl"]));
                let media_url = str_field(item, &["webVideoUrl", "videoUrl"]);
                if thumb.is_some() || media_url.is_some() {
                    recent_videos.push(StoryPreviewItem {
                        id: vid_id.unwrap_or_else(|| format!("tt-{}", recent_videos.len() + 1)),
                        media_type: if is_repost {
                            "repost".to_string()
                        } else {
                            "video".to_string()
                        },
                        thumbnail_url: thumb,
                        media_url,
                        taken_at: str_field(item, &["createTimeISO", "createTime"]),
                    });
                }
            }
            let reposts_count = i64_field(author, &["repostCount", "repostsCount", "totalReposts"])
                .or_else(|| (repost_items_count > 0).then_some(repost_items_count));

            return Ok(AccountProfileSnapshot {
                platform: "tiktok".to_string(),
                platform_account_id: str_field(author, &["id", "userId"]),
                username: resolved,
                display_name: str_field(author, &["nickName", "nickname", "name"]),
                biography: str_field(author, &["signature", "bio", "description"]),
                avatar_url: str_field(
                    author,
                    &[
                        "avatar",
                        "avatarLarger",
                        "avatarMedium",
                        "avatarThumb",
                        "originalAvatarUrl",
                        "profilePicUrl",
                    ],
                ),
                is_private: bool_field(author, &["privateAccount", "isPrivate"]),
                is_verified: bool_field(author, &["verified", "isVerified"]),
                followers_count: i64_field(
                    author,
                    &["fans", "followerCount", "followersCount", "followers"],
                ),
                following_count: i64_field(
                    author,
                    &["following", "followingCount", "follows"],
                ),
                media_count: i64_field(
                    author,
                    &["video", "videoCount", "videosCount", "postsCount"],
                ),
                likes_count: i64_field(
                    author,
                    &["heart", "heartCount", "likesCount", "diggCount"],
                ),
                reposts_count,
                data_source: Some("apify".to_string()),
                is_partial: false,
                has_active_stories: false,
                stories: recent_videos,
                observed_at: observed_at.to_string(),
            });
        }

        let resolved = str_field(&first, &["username", "handle"])
            .unwrap_or_else(|| clean.to_string());
        let latest_posts: Vec<StoryPreviewItem> = first
            .get("latestPosts")
            .and_then(|p| p.as_array())
            .map(|arr| {
                arr.iter()
                    .take(6)
                    .filter_map(|p| {
                        let id = str_field(p, &["id", "shortCode"])?;
                        let post_type = str_field(p, &["type"]).unwrap_or_default();
                        let is_vid = post_type.to_ascii_lowercase().contains("video")
                            || post_type.to_ascii_lowercase().contains("reel");
                        Some(StoryPreviewItem {
                            id,
                            media_type: if is_vid {
                                "post_video".to_string()
                            } else {
                                "post_photo".to_string()
                            },
                            thumbnail_url: str_field(p, &["displayUrl", "thumbnailUrl"]),
                            media_url: str_field(p, &["url", "displayUrl"]),
                            taken_at: str_field(p, &["timestamp"]),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(AccountProfileSnapshot {
            platform: "instagram".to_string(),
            platform_account_id: str_field(&first, &["id", "pk", "userId"]),
            username: resolved,
            display_name: str_field(&first, &["fullName", "full_name", "name"]),
            biography: str_field(&first, &["biography", "bio"]),
            avatar_url: str_field(
                &first,
                &["profilePicUrlHD", "profilePicUrl", "profile_pic_url"],
            ),
            is_private: bool_field(&first, &["private", "isPrivate", "is_private"]),
            is_verified: bool_field(&first, &["verified", "isVerified", "is_verified"]),
            followers_count: i64_field(&first, &["followersCount", "follower_count"]),
            following_count: i64_field(&first, &["followsCount", "followingCount", "following_count"]),
            media_count: i64_field(&first, &["postsCount", "media_count"]),
            likes_count: None,
            reposts_count: None,
            data_source: Some("apify".to_string()),
            is_partial: false,
            has_active_stories: false,
            stories: latest_posts,
            observed_at: observed_at.to_string(),
        })
    }

    fn fetch_ig_edge_list(
        &self,
        handle: &str,
        data_to_scrape: &str,
        relationship_type: &str,
    ) -> Result<Vec<DiscoveredNeighbor>, NeighborPageResult> {
        let payload = json!({
            "usernames": [handle],
            "dataToScrape": data_to_scrape,
            "resultsLimit": self.results_limit
        });
        let Ok((status, val)) =
            self.post_actor_sync("apify~instagram-followers-following-scraper", 120, payload)
        else {
            return Err(NeighborPageResult::TransientFailure {
                error_code: "network_error",
            });
        };

        if let Some(err) = map_actor_error(status) {
            return Err(err);
        }

        let items = extract_dataset_items(&val);
        let mut collected = Vec::with_capacity(items.len());
        for item in items {
            let Some(username) = str_field(&item, &["username", "handle", "user_name"]) else {
                continue;
            };
            collected.push(DiscoveredNeighbor {
                platform: "instagram".to_string(),
                platform_account_id: str_field(&item, &["id", "pk", "userId"]),
                primary_handle: Some(username),
                display_name: str_field(&item, &["full_name", "fullName", "name"]),
                relationship_type: relationship_type.to_string(),
                direction: RelationshipDirection::Directed,
            });
        }
        Ok(collected)
    }

    fn fetch_tiktok_neighbors(&self, handle: &str) -> NeighborPageResult {
        let payload = json!({
            "profiles": [handle],
            "maxFollowersPerProfile": self.results_limit,
            "maxFollowingPerProfile": self.results_limit
        });
        let Ok((status, val)) =
            self.post_actor_sync("clockworks~tiktok-followers-scraper", 120, payload)
        else {
            return NeighborPageResult::TransientFailure {
                error_code: "network_error",
            };
        };

        if let Some(err) = map_actor_error(status) {
            return err;
        }

        let items = extract_dataset_items(&val);
        let mut neighbors = Vec::with_capacity(items.len());
        for item in items {
            let author = item.get("authorMeta").unwrap_or(&item);
            let Some(username) = str_field(author, &["uniqueId", "name", "username"]) else {
                continue;
            };
            let rel_raw = str_field(&item, &["connectionType", "relationshipType", "type"])
                .unwrap_or_else(|| "followers".to_string());
            let relationship_type = if rel_raw.to_ascii_lowercase().contains("follow")
                && !rel_raw.to_ascii_lowercase().contains("follower")
            {
                "follows".to_string()
            } else {
                "followed_by".to_string()
            };
            neighbors.push(DiscoveredNeighbor {
                platform: "tiktok".to_string(),
                platform_account_id: str_field(author, &["id", "uid"]),
                primary_handle: Some(username),
                display_name: str_field(author, &["nickname", "nickName"]),
                relationship_type,
                direction: RelationshipDirection::Directed,
            });
        }

        let completeness = completeness_of(&neighbors, self.results_limit);
        NeighborPageResult::Page(NeighborPage {
            neighbors,
            next_cursor: None,
            authorization_scope: "apify_public".to_string(),
            completeness,
        })
    }
}

/// A list that filled the limit was probably cut, so it is not complete.
fn completeness_of(neighbors: &[DiscoveredNeighbor], limit: usize) -> ScanCompleteness {
    let capped = ["follows", "followed_by"]
        .iter()
        .any(|t| neighbors.iter().filter(|n| n.relationship_type == *t).count() >= limit);
    if capped {
        ScanCompleteness::Partial
    } else {
        ScanCompleteness::Complete
    }
}

impl DiscoverySource for ApifyConnector {
    fn source_id(&self) -> &str {
        if self.platform == "tiktok" {
            "apify_tiktok"
        } else {
            "apify_instagram"
        }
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

        if self.platform == "tiktok" {
            return self.fetch_tiktok_neighbors(handle);
        }

        let mut neighbors = match self.fetch_ig_edge_list(handle, "following", "follows") {
            Ok(list) => list,
            Err(early) => return early,
        };

        match self.fetch_ig_edge_list(handle, "followers", "followed_by") {
            Ok(list) => neighbors.extend(list),
            Err(early) => {
                if neighbors.is_empty() {
                    return early;
                }
                return NeighborPageResult::Page(NeighborPage {
                    neighbors,
                    next_cursor: None,
                    authorization_scope: "apify_public".to_string(),
                    completeness: ScanCompleteness::Partial,
                });
            }
        }

        let completeness = completeness_of(&neighbors, self.results_limit);
        NeighborPageResult::Page(NeighborPage {
            neighbors,
            next_cursor: None,
            authorization_scope: "apify_public".to_string(),
            completeness,
        })
    }
}

fn map_actor_error(status: StatusCode) -> Option<NeighborPageResult> {
    if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
        return Some(NeighborPageResult::NotAuthorized {
            authorization_scope: "apify_restricted".to_string(),
            reason: "not_authorized",
        });
    }
    if status == StatusCode::TOO_MANY_REQUESTS {
        return Some(NeighborPageResult::TransientFailure {
            error_code: "rate_limited",
        });
    }
    if status == StatusCode::REQUEST_TIMEOUT || status == StatusCode::GATEWAY_TIMEOUT {
        return Some(NeighborPageResult::TransientFailure {
            error_code: "timeout",
        });
    }
    if !status.is_success() {
        return Some(NeighborPageResult::TransientFailure {
            error_code: "upstream_error",
        });
    }
    None
}

fn extract_dataset_items(val: &Value) -> Vec<Value> {
    if let Some(arr) = val.as_array() {
        return arr.clone();
    }
    if let Some(arr) = val.get("items").and_then(|v| v.as_array()) {
        return arr.clone();
    }
    if let Some(arr) = val.get("data").and_then(|v| v.as_array()) {
        return arr.clone();
    }
    Vec::new()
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

fn f64_field(v: &Value, keys: &[&str]) -> Option<f64> {
    for k in keys {
        if let Some(n) = v.get(*k).and_then(|x| x.as_f64()) {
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
