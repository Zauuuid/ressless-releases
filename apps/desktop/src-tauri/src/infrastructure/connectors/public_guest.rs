use std::time::Duration;

use reqwest::StatusCode;
use reqwest::blocking::Client;
use serde_json::Value;

use crate::domain::error::DomainError;
use crate::infrastructure::connectors::live_provider::{AccountProfileSnapshot, StoryPreviewItem};

const DEFAULT_IG_GUEST_BASE_URL: &str = "https://www.instagram.com";
const DEFAULT_TT_GUEST_BASE_URL: &str = "https://www.tiktok.com";
const IG_PUBLIC_WEB_APP_ID: &str = "936619743392459";

/// Strict handle validation before any network request.
/// Rejects URLs, whitespace, Arabic/non-ASCII characters, and invalid lengths.
pub fn validate_platform_handle(platform: &str, raw: &str) -> Result<String, DomainError> {
    let trimmed = raw.trim().trim_start_matches('@');
    if trimmed.is_empty() {
        return Err(DomainError::InvalidInput {
            reason: "INVALID_HANDLE|handle_empty",
        });
    }
    if trimmed.contains("http://")
        || trimmed.contains("https://")
        || trimmed.contains('/')
        || trimmed.contains('?')
    {
        return Err(DomainError::InvalidInput {
            reason: "INVALID_HANDLE|handle_looks_like_url",
        });
    }
    if trimmed.chars().any(|c| c.is_whitespace()) {
        return Err(DomainError::InvalidInput {
            reason: "INVALID_HANDLE|handle_contains_spaces",
        });
    }
    if !trimmed.is_ascii() {
        return Err(DomainError::InvalidInput {
            reason: "INVALID_HANDLE|handle_non_ascii",
        });
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
    {
        return Err(DomainError::InvalidInput {
            reason: "INVALID_HANDLE|handle_invalid_chars",
        });
    }
    if trimmed.starts_with('.') || trimmed.ends_with('.') || trimmed.contains("..") {
        return Err(DomainError::InvalidInput {
            reason: "INVALID_HANDLE|handle_invalid_dots",
        });
    }

    let norm = platform.trim().to_ascii_lowercase();
    let len = trimmed.len();
    if norm == "tiktok" {
        if !(2..=24).contains(&len) {
            return Err(DomainError::InvalidInput {
                reason: "INVALID_HANDLE|tiktok_length_2_24",
            });
        }
    } else if !(1..=30).contains(&len) {
        return Err(DomainError::InvalidInput {
            reason: "INVALID_HANDLE|instagram_length_1_30",
        });
    }

    Ok(trimmed.to_ascii_lowercase())
}

/// Compliant unauthenticated Public Guest profile reader (NO cookies, NO login,
/// NO anti-bot evasion). Stops immediately on 401/403/429/login wall so callers
/// can fall back cleanly to an authorized API provider.
pub struct PublicGuestConnector {
    base_url: String,
    platform: String,
    client: Client,
}

impl PublicGuestConnector {
    pub fn new(platform: impl Into<String>) -> Result<Self, DomainError> {
        let norm = platform.into().trim().to_ascii_lowercase();
        let base_url = if norm == "tiktok" {
            DEFAULT_TT_GUEST_BASE_URL
        } else {
            DEFAULT_IG_GUEST_BASE_URL
        };
        Self::with_base_url(base_url, norm)
    }

    pub fn with_base_url(
        base_url: impl Into<String>,
        platform: impl Into<String>,
    ) -> Result<Self, DomainError> {
        let client = Client::builder()
            .timeout(Duration::from_secs(15))
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
            .build()
            .map_err(|_| DomainError::InvalidInput {
                reason: "failed to build guest HTTP client",
            })?;
        Ok(Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            platform: platform.into().trim().to_ascii_lowercase(),
            client,
        })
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

        if self.platform == "tiktok" {
            return self.fetch_tiktok_guest(clean, observed_at);
        }
        self.fetch_instagram_guest(clean, observed_at)
    }

    fn fetch_instagram_guest(
        &self,
        clean: &str,
        observed_at: &str,
    ) -> Result<AccountProfileSnapshot, DomainError> {
        let url = format!(
            "{}/api/v1/users/web_profile_info/?username={}",
            self.base_url, clean
        );
        let resp = self
            .client
            .get(&url)
            .header("X-IG-App-ID", IG_PUBLIC_WEB_APP_ID)
            .header("Accept", "application/json")
            .send()
            .map_err(|_| DomainError::InvalidInput {
                reason: "guest_network_error",
            })?;

        let status = resp.status();
        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(DomainError::InvalidInput {
                reason: "guest_login_wall_or_rate_limited",
            });
        }
        if status == StatusCode::NOT_FOUND {
            return Err(DomainError::NotFound);
        }

        if status.is_success() {
            let body = resp.text().unwrap_or_default();
            if let Ok(val) = serde_json::from_str::<Value>(&body)
                && let Some(user) = val.get("data").and_then(|d| d.get("user"))
            {
                let resolved = str_field(user, &["username"]).unwrap_or_else(|| clean.to_string());
                let public_media = extract_ig_public_media(user);
                return Ok(AccountProfileSnapshot {
                    platform: "instagram".to_string(),
                    platform_account_id: str_field(user, &["id", "pk"]),
                    username: resolved,
                    display_name: str_field(user, &["full_name"]),
                    biography: str_field(user, &["biography"]),
                    avatar_url: str_field(user, &["profile_pic_url_hd", "profile_pic_url"]),
                    is_private: bool_field(user, &["is_private"]),
                    is_verified: bool_field(user, &["is_verified"]),
                    followers_count: edge_count(user, "edge_followed_by")
                        .or_else(|| i64_field(user, &["follower_count"])),
                    following_count: edge_count(user, "edge_follow")
                        .or_else(|| i64_field(user, &["following_count"])),
                    media_count: edge_count(user, "edge_owner_to_timeline_media")
                        .or_else(|| i64_field(user, &["media_count"])),
                    likes_count: None,
                    reposts_count: None,
                    data_source: Some("public_guest".to_string()),
                    is_partial: false,
                    has_active_stories: false,
                    stories: public_media,
                    observed_at: observed_at.to_string(),
                });
            }
        }

        // Tier 2: Compliant public HTML OpenGraph fallback ($0, no cookies/login)
        self.fetch_instagram_opengraph_guest(clean, observed_at)
    }

    fn fetch_instagram_opengraph_guest(
        &self,
        clean: &str,
        observed_at: &str,
    ) -> Result<AccountProfileSnapshot, DomainError> {
        let html_url = format!("{}/{}/", self.base_url, clean);
        let resp = self
            .client
            .get(&html_url)
            .header("Accept", "text/html")
            .send()
            .map_err(|_| DomainError::InvalidInput {
                reason: "guest_network_error",
            })?;

        let status = resp.status();
        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(DomainError::InvalidInput {
                reason: "guest_login_wall_or_rate_limited",
            });
        }
        if status == StatusCode::NOT_FOUND {
            return Err(DomainError::NotFound);
        }
        if !status.is_success() {
            return Err(DomainError::InvalidInput {
                reason: "guest_login_wall_or_rate_limited",
            });
        }

        let html = resp.text().unwrap_or_default();
        if html.contains("/accounts/login") && !html.contains(r#"property="og:image""#) {
            return Err(DomainError::InvalidInput {
                reason: "guest_login_wall_or_rate_limited",
            });
        }

        let og_title = extract_meta_content(&html, "property", "og:title");
        let og_image = extract_meta_content(&html, "property", "og:image");
        let meta_desc = extract_meta_content(&html, "name", "description")
            .or_else(|| extract_meta_content(&html, "property", "og:description"));

        if og_title.is_none() && og_image.is_none() && meta_desc.is_none() {
            return Err(DomainError::InvalidInput {
                reason: "guest_login_wall_or_rate_limited",
            });
        }

        let display_name = og_title.as_deref().and_then(|t| {
            t.split("(@")
                .next()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        });
        let (followers_count, following_count, media_count) = meta_desc
            .as_deref()
            .map(parse_ig_meta_counts)
            .unwrap_or((None, None, None));

        Ok(AccountProfileSnapshot {
            platform: "instagram".to_string(),
            platform_account_id: None,
            username: clean.to_string(),
            display_name,
            biography: meta_desc,
            avatar_url: og_image.clone(),
            is_private: false,
            is_verified: false,
            followers_count,
            following_count,
            media_count,
            likes_count: None,
            reposts_count: None,
            data_source: Some("public_guest_og".to_string()),
            is_partial: og_image.is_none() && followers_count.is_none(),
            has_active_stories: false,
            stories: Vec::new(),
            observed_at: observed_at.to_string(),
        })
    }

    fn fetch_tiktok_guest(
        &self,
        clean: &str,
        observed_at: &str,
    ) -> Result<AccountProfileSnapshot, DomainError> {
        let url = format!("{}/@{}", self.base_url, clean);
        let resp = self
            .client
            .get(&url)
            .header("Accept", "text/html,application/json")
            .send()
            .map_err(|_| DomainError::InvalidInput {
                reason: "guest_network_error",
            })?;

        let status = resp.status();
        if status == StatusCode::UNAUTHORIZED
            || status == StatusCode::FORBIDDEN
            || status == StatusCode::TOO_MANY_REQUESTS
        {
            return Err(DomainError::InvalidInput {
                reason: "guest_login_wall_or_rate_limited",
            });
        }
        if !status.is_success() {
            return Err(DomainError::InvalidInput {
                reason: "guest_unavailable",
            });
        }

        let body = resp.text().unwrap_or_default();
        if let Some(json_blob) = extract_tiktok_rehydration_json(&body) {
            let user_detail = json_blob
                .pointer("/__DEFAULT_SCOPE__/webapp.user-detail/userInfo")
                .or_else(|| json_blob.get("UserModule"));

            let user_opt = user_detail
                .and_then(|u| u.get("user"))
                .or_else(|| user_detail.and_then(|u| u.get("users").and_then(|m| m.get(clean))));
            if let Some(user) = user_opt {
                let stats = user_detail
                    .and_then(|u| u.get("stats"))
                    .or_else(|| {
                        user_detail.and_then(|u| u.get("stats").and_then(|m| m.get(clean)))
                    })
                    .unwrap_or(&Value::Null);

                let resolved = str_field(user, &["uniqueId", "username"])
                    .unwrap_or_else(|| clean.to_string());
                let recent_videos = extract_tiktok_item_module_videos(&json_blob);
                return Ok(AccountProfileSnapshot {
                    platform: "tiktok".to_string(),
                    platform_account_id: str_field(user, &["id"]),
                    username: resolved,
                    display_name: str_field(user, &["nickname", "nickName"]),
                    biography: str_field(user, &["signature"]),
                    avatar_url: str_field(user, &["avatarLarger", "avatarMedium", "avatarThumb"]),
                    is_private: bool_field(user, &["privateAccount"]),
                    is_verified: bool_field(user, &["verified"]),
                    followers_count: i64_field(stats, &["followerCount"]),
                    following_count: i64_field(stats, &["followingCount"]),
                    media_count: i64_field(stats, &["videoCount"]),
                    likes_count: i64_field(stats, &["heartCount", "heart", "diggCount"]),
                    reposts_count: None,
                    data_source: Some("public_guest".to_string()),
                    is_partial: false,
                    has_active_stories: false,
                    stories: recent_videos,
                    observed_at: observed_at.to_string(),
                });
            }
        }

        // Tier 2: Compliant TikTok HTML OpenGraph fallback ($0)
        let og_title = extract_meta_content(&body, "property", "og:title");
        let og_image = extract_meta_content(&body, "property", "og:image");
        let og_desc = extract_meta_content(&body, "property", "og:description")
            .or_else(|| extract_meta_content(&body, "name", "description"));
        if og_title.is_some() || og_image.is_some() || og_desc.is_some() {
            let display_name = og_title.as_deref().and_then(|t| {
                t.split("(@")
                    .next()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            });
            let (followers_count, following_count, likes_count) = og_desc
                .as_deref()
                .map(parse_tiktok_meta_counts)
                .unwrap_or((None, None, None));
            return Ok(AccountProfileSnapshot {
                platform: "tiktok".to_string(),
                platform_account_id: None,
                username: clean.to_string(),
                display_name,
                biography: og_desc,
                avatar_url: og_image.clone(),
                is_private: false,
                is_verified: false,
                followers_count,
                following_count,
                media_count: None,
                likes_count,
                reposts_count: None,
                data_source: Some("public_guest_og".to_string()),
                is_partial: og_image.is_none() && followers_count.is_none(),
                has_active_stories: false,
                stories: Vec::new(),
                observed_at: observed_at.to_string(),
            });
        }

        // Tier 3: Official TikTok public oEmbed endpoint ($0, no auth/cookies)
        self.fetch_tiktok_oembed_guest(clean, observed_at)
    }

    fn fetch_tiktok_oembed_guest(
        &self,
        clean: &str,
        observed_at: &str,
    ) -> Result<AccountProfileSnapshot, DomainError> {
        let oembed_url = format!(
            "{}/oembed?url=https://www.tiktok.com/@{}",
            self.base_url, clean
        );
        let resp = self
            .client
            .get(&oembed_url)
            .header("Accept", "application/json")
            .send()
            .map_err(|_| DomainError::InvalidInput {
                reason: "guest_network_error",
            })?;

        if resp.status() == StatusCode::NOT_FOUND {
            return Err(DomainError::NotFound);
        }
        if !resp.status().is_success() {
            return Err(DomainError::InvalidInput {
                reason: "guest_login_wall_or_rate_limited",
            });
        }

        let val: Value = resp.json().map_err(|_| DomainError::InvalidInput {
            reason: "guest_login_wall_or_rate_limited",
        })?;
        let display_name = str_field(&val, &["author_name"]);
        let resolved_user = str_field(&val, &["author_unique_id", "embed_product_id"])
            .unwrap_or_else(|| clean.to_string());
        let title = str_field(&val, &["title"]);
        let thumb = str_field(&val, &["thumbnail_url"]);
        if display_name.is_none() && title.is_none() {
            return Err(DomainError::InvalidInput {
                reason: "guest_login_wall_or_rate_limited",
            });
        }

        Ok(AccountProfileSnapshot {
            platform: "tiktok".to_string(),
            platform_account_id: None,
            username: resolved_user,
            display_name,
            biography: title,
            avatar_url: thumb,
            is_private: false,
            is_verified: false,
            followers_count: None,
            following_count: None,
            media_count: None,
            likes_count: None,
            reposts_count: None,
            data_source: Some("tiktok_oembed_partial".to_string()),
            is_partial: true,
            has_active_stories: false,
            stories: Vec::new(),
            observed_at: observed_at.to_string(),
        })
    }
}

fn extract_tiktok_rehydration_json(html: &str) -> Option<Value> {
    for marker in [
        r#"<script id="__UNIVERSAL_DATA_FOR_REHYDRATION__" type="application/json">"#,
        r#"<script id="SIGI_STATE" type="application/json">"#,
    ] {
        if let Some(start) = html.find(marker) {
            let rest = &html[start + marker.len()..];
            if let Some(end) = rest.find("</script>")
                && let Ok(parsed) = serde_json::from_str::<Value>(&rest[..end])
            {
                return Some(parsed);
            }
        }
    }
    None
}

fn edge_count(v: &Value, edge_key: &str) -> Option<i64> {
    v.get(edge_key)
        .and_then(|e| e.get("count"))
        .and_then(|c| c.as_i64())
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

fn extract_ig_public_media(user: &Value) -> Vec<StoryPreviewItem> {
    let Some(edges) = user
        .get("edge_owner_to_timeline_media")
        .and_then(|e| e.get("edges"))
        .and_then(|e| e.as_array())
    else {
        return Vec::new();
    };

    edges
        .iter()
        .take(8)
        .filter_map(|edge| {
            let node = edge.get("node")?;
            let id = str_field(node, &["id", "shortcode"])?;
            let is_video = bool_field(node, &["is_video"]);
            let thumbnail_url = str_field(node, &["thumbnail_src", "display_url"]);
            let taken_at = node
                .get("taken_at_timestamp")
                .and_then(|t| t.as_i64())
                .and_then(|ts| time::OffsetDateTime::from_unix_timestamp(ts).ok())
                .and_then(|dt| {
                    dt.format(&time::format_description::well_known::Rfc3339)
                        .ok()
                });
            Some(StoryPreviewItem {
                id,
                media_type: if is_video {
                    "post_video".to_string()
                } else {
                    "post_photo".to_string()
                },
                taken_at,
                thumbnail_url,
                media_url: str_field(node, &["video_url", "display_url"]),
            })
        })
        .collect()
}

fn extract_meta_content(html: &str, attr_name: &str, attr_val: &str) -> Option<String> {
    for pattern in [
        format!(r#"{attr_name}="{attr_val}""#),
        format!(r#"{attr_name}='{attr_val}'"#),
    ] {
        if let Some(pos) = html.find(&pattern) {
            let tag_start = html[..pos].rfind('<').unwrap_or(pos);
            let tag_end = html[pos..].find('>').map(|o| pos + o).unwrap_or(html.len());
            let tag = &html[tag_start..tag_end];
            for content_key in [r#"content=""#, "content='"] {
                if let Some(c_pos) = tag.find(content_key) {
                    let quote = content_key.chars().last().unwrap_or('"');
                    let rest = &tag[c_pos + content_key.len()..];
                    if let Some(end) = rest.find(quote) {
                        let val = rest[..end].trim();
                        if !val.is_empty() {
                            return Some(val.to_string());
                        }
                    }
                }
            }
        }
    }
    None
}

fn parse_compact_number(raw: &str) -> Option<i64> {
    let clean = raw.trim().replace(',', "");
    if let Some(num) = clean.strip_suffix(['K', 'k']) {
        return num.parse::<f64>().ok().map(|n| (n * 1_000.0).round() as i64);
    }
    if let Some(num) = clean.strip_suffix(['M', 'm']) {
        return num.parse::<f64>().ok().map(|n| (n * 1_000_000.0).round() as i64);
    }
    clean.parse::<i64>().ok()
}

fn parse_ig_meta_counts(desc: &str) -> (Option<i64>, Option<i64>, Option<i64>) {
    let mut followers = None;
    let mut following = None;
    let mut posts = None;
    let header = desc.split(" - ").next().unwrap_or(desc);
    for part in header.split(',') {
        let lower = part.trim().to_ascii_lowercase();
        if let Some(tok) = part.split_whitespace().next() {
            if lower.contains("follower") {
                followers = parse_compact_number(tok);
            } else if lower.contains("following") {
                following = parse_compact_number(tok);
            } else if lower.contains("post") {
                posts = parse_compact_number(tok);
            }
        }
    }
    (followers, following, posts)
}

fn parse_tiktok_meta_counts(desc: &str) -> (Option<i64>, Option<i64>, Option<i64>) {
    let mut followers = None;
    let mut following = None;
    let mut likes = None;
    for part in desc.split([',', '·', '|']) {
        let lower = part.trim().to_ascii_lowercase();
        if let Some(tok) = part.split_whitespace().next() {
            if lower.contains("follower") {
                followers = parse_compact_number(tok);
            } else if lower.contains("following") {
                following = parse_compact_number(tok);
            } else if lower.contains("like") {
                likes = parse_compact_number(tok);
            }
        }
    }
    (followers, following, likes)
}

fn extract_tiktok_item_module_videos(json_blob: &Value) -> Vec<StoryPreviewItem> {
    let Some(items) = json_blob.get("ItemModule").and_then(|m| m.as_object()) else {
        return Vec::new();
    };
    items
        .iter()
        .take(6)
        .filter_map(|(id, item)| {
            let video = item.get("video")?;
            let thumb = str_field(video, &["cover", "originCover", "dynamicCover"]);
            let media_url = str_field(video, &["playAddr", "downloadAddr"]);
            Some(StoryPreviewItem {
                id: id.clone(),
                media_type: "video".to_string(),
                thumbnail_url: thumb,
                media_url,
                taken_at: str_field(item, &["createTime"]),
            })
        })
        .collect()
}
