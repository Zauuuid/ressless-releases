use serde_json::Value;

use crate::domain::RelationshipDirection;

use super::export_adapter::{
    ExportAdapter, ExportFileInput, ExportIssue, ImportReport, NormalizedExportEdge,
    ParsedExportBundle, base_file_name_lower, deduplicate_edges, make_canonical_key,
    normalize_handle, parse_flexible_timestamp, validate_export_json_file,
};

/// Robust adapter for official TikTok "Download your data" JSON exports.
/// Supports combined `user_data_tiktok.json` (`Activity` / `Your Activity`)
/// as well as standalone `follower_list.json` / `following_list.json` files.
#[derive(Debug, Default, Clone, Copy)]
pub struct TikTokExportAdapter;

impl ExportAdapter for TikTokExportAdapter {
    fn adapter_id(&self) -> &'static str {
        "tiktok_official_export"
    }

    fn platform(&self) -> &'static str {
        "tiktok"
    }

    fn parse_export(
        &self,
        owner_handle: &str,
        owner_platform_id: Option<&str>,
        files: &[ExportFileInput],
        fallback_observed_at: &str,
    ) -> Result<ParsedExportBundle, String> {
        let owner_norm = normalize_handle(owner_handle)
            .ok_or_else(|| "Owner handle must not be empty for TikTok export.".to_string())?;
        let owner_key = make_canonical_key("tiktok", owner_platform_id, &owner_norm)?;

        if files.is_empty() {
            return Err("No export files provided for TikTok import.".to_string());
        }

        let mut files_loaded = Vec::new();
        let mut missing_optional_files = Vec::new();
        let mut warnings = Vec::new();
        let mut errors = Vec::new();
        let mut raw_edges = Vec::new();
        let mut records_skipped = 0usize;

        let mut saw_followers = false;
        let mut saw_following = false;

        for file in files {
            let base = base_file_name_lower(&file.file_name);
            if !base.ends_with(".json") {
                warnings.push(ExportIssue {
                    file_name: file.file_name.clone(),
                    message: "Skipped non-JSON file.".to_string(),
                });
                continue;
            }

            let text = match validate_export_json_file(file) {
                Ok(t) => t,
                Err(msg) => {
                    errors.push(ExportIssue {
                        file_name: file.file_name.clone(),
                        message: msg,
                    });
                    continue;
                }
            };

            let root: Value = match serde_json::from_str(text) {
                Ok(v) => v,
                Err(err) => {
                    errors.push(ExportIssue {
                        file_name: file.file_name.clone(),
                        message: format!("Invalid JSON: {err}"),
                    });
                    continue;
                }
            };

            files_loaded.push(file.file_name.clone());

            let followers_list = extract_tiktok_list(
                &root,
                &[
                    &["Activity", "Follower List", "FansList"],
                    &["Your Activity", "Follower", "FansList"],
                    &["Follower List", "FansList"],
                    &["FansList"],
                ],
                base.contains("follower"),
            );

            if let Some(entries) = followers_list {
                saw_followers = true;
                for entry in entries {
                    match parse_tiktok_entry(entry, fallback_observed_at) {
                        Some((peer_handle, observed_at)) => {
                            if let Ok(peer_key) = make_canonical_key("tiktok", None, &peer_handle) {
                                // Fan -> Owner
                                raw_edges.push(NormalizedExportEdge {
                                    source_platform: "tiktok".to_string(),
                                    source_account_id: None,
                                    source_handle: peer_handle,
                                    source_canonical_key: peer_key,
                                    target_platform: "tiktok".to_string(),
                                    target_account_id: owner_platform_id.map(str::to_string),
                                    target_handle: owner_norm.clone(),
                                    target_canonical_key: owner_key.clone(),
                                    relationship_type: "follows".to_string(),
                                    direction: RelationshipDirection::Directed,
                                    observed_at,
                                    source_file: file.file_name.clone(),
                                });
                            } else {
                                records_skipped += 1;
                            }
                        }
                        None => records_skipped += 1,
                    }
                }
            }

            let following_list = extract_tiktok_list(
                &root,
                &[
                    &["Activity", "Following List", "Following"],
                    &["Your Activity", "Following", "Following"],
                    &["Following List", "Following"],
                    &["Following"],
                ],
                base.contains("following"),
            );

            if let Some(entries) = following_list {
                saw_following = true;
                for entry in entries {
                    match parse_tiktok_entry(entry, fallback_observed_at) {
                        Some((peer_handle, observed_at)) => {
                            if let Ok(peer_key) = make_canonical_key("tiktok", None, &peer_handle) {
                                // Owner -> Following
                                raw_edges.push(NormalizedExportEdge {
                                    source_platform: "tiktok".to_string(),
                                    source_account_id: owner_platform_id.map(str::to_string),
                                    source_handle: owner_norm.clone(),
                                    source_canonical_key: owner_key.clone(),
                                    target_platform: "tiktok".to_string(),
                                    target_account_id: None,
                                    target_handle: peer_handle,
                                    target_canonical_key: peer_key,
                                    relationship_type: "follows".to_string(),
                                    direction: RelationshipDirection::Directed,
                                    observed_at,
                                    source_file: file.file_name.clone(),
                                });
                            } else {
                                records_skipped += 1;
                            }
                        }
                        None => records_skipped += 1,
                    }
                }
            }
        }

        if files_loaded.is_empty() {
            let reason = errors
                .first()
                .or_else(|| warnings.first())
                .map(|i| i.message.clone())
                .unwrap_or_else(|| "No valid TikTok export JSON files were loaded.".to_string());
            return Err(format!("TikTok export failed validation: {reason}"));
        }

        if !saw_followers {
            missing_optional_files.push("Follower List (FansList)".to_string());
        }
        if !saw_following {
            missing_optional_files.push("Following List (Following)".to_string());
        }

        let is_partial = !missing_optional_files.is_empty() || !errors.is_empty();
        let (edges, duplicates_merged) = deduplicate_edges(raw_edges);
        let records_accepted = edges.len();

        Ok(ParsedExportBundle {
            edges,
            report: ImportReport {
                adapter_id: self.adapter_id().to_string(),
                platform: self.platform().to_string(),
                files_loaded,
                missing_optional_files,
                records_accepted,
                duplicates_merged,
                records_skipped,
                is_partial,
                warnings,
                errors,
            },
        })
    }
}

fn extract_tiktok_list<'a>(
    root: &'a Value,
    paths: &[&[&str]],
    allow_root_array: bool,
) -> Option<&'a Vec<Value>> {
    for path in paths {
        let mut cursor = root;
        let mut matched = true;
        for segment in *path {
            if let Some(next) = cursor.get(*segment) {
                cursor = next;
            } else {
                matched = false;
                break;
            }
        }
        if matched && let Some(arr) = cursor.as_array() {
            return Some(arr);
        }
    }
    if allow_root_array {
        return root.as_array();
    }
    None
}

fn parse_tiktok_entry(entry: &Value, fallback_observed_at: &str) -> Option<(String, String)> {
    let raw_handle = entry
        .get("UserName")
        .and_then(Value::as_str)
        .or_else(|| entry.get("Username").and_then(Value::as_str))
        .or_else(|| entry.get("username").and_then(Value::as_str))
        .or_else(|| entry.get("userName").and_then(Value::as_str))?;

    let handle = normalize_handle(raw_handle)?;
    let ts_val = entry
        .get("Date")
        .or_else(|| entry.get("date"))
        .or_else(|| entry.get("timestamp"));
    let observed_at = parse_flexible_timestamp(ts_val, fallback_observed_at);
    Some((handle, observed_at))
}
