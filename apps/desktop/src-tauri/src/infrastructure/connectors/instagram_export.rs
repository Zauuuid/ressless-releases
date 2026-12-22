use serde_json::Value;

use crate::domain::RelationshipDirection;

use super::export_adapter::{
    ExportAdapter, ExportFileInput, ExportIssue, ImportReport, NormalizedExportEdge,
    ParsedExportBundle, base_file_name_lower, deduplicate_edges, make_canonical_key,
    normalize_handle, parse_flexible_timestamp, validate_export_json_file,
};

/// Robust adapter for official Instagram "Download your information" JSON exports.
/// Supports multi-file `followers_1.json`..`followers_N.json` and `following.json`,
/// both legacy (`string_list_data[0].value`) and newer (`entry.title`) Meta schemas.
#[derive(Debug, Default, Clone, Copy)]
pub struct InstagramExportAdapter;

impl ExportAdapter for InstagramExportAdapter {
    fn adapter_id(&self) -> &'static str {
        "instagram_official_export"
    }

    fn platform(&self) -> &'static str {
        "instagram"
    }

    fn parse_export(
        &self,
        owner_handle: &str,
        owner_platform_id: Option<&str>,
        files: &[ExportFileInput],
        fallback_observed_at: &str,
    ) -> Result<ParsedExportBundle, String> {
        let owner_norm = normalize_handle(owner_handle)
            .ok_or_else(|| "Owner handle must not be empty for Instagram export.".to_string())?;
        let owner_key = make_canonical_key("instagram", owner_platform_id, &owner_norm)?;

        if files.is_empty() {
            return Err("No export files provided for Instagram import.".to_string());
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
            let is_followers_file = base.starts_with("followers") && base.ends_with(".json");
            let is_following_file = base == "following.json";

            if !is_followers_file && !is_following_file {
                warnings.push(ExportIssue {
                    file_name: file.file_name.clone(),
                    message: "Skipped unrecognized file name (expected followers_*.json or following.json).".to_string(),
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
            if is_followers_file {
                saw_followers = true;
                let entries = extract_instagram_entries(&root, &["relationships_followers"]);
                for entry in entries {
                    match parse_ig_entry(entry, fallback_observed_at) {
                        Some((peer_handle, observed_at)) => {
                            if let Ok(peer_key) = make_canonical_key("instagram", None, &peer_handle)
                            {
                                // Follower -> Owner
                                raw_edges.push(NormalizedExportEdge {
                                    source_platform: "instagram".to_string(),
                                    source_account_id: None,
                                    source_handle: peer_handle,
                                    source_canonical_key: peer_key,
                                    target_platform: "instagram".to_string(),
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
            } else if is_following_file {
                saw_following = true;
                let entries = extract_instagram_entries(&root, &["relationships_following"]);
                for entry in entries {
                    match parse_ig_entry(entry, fallback_observed_at) {
                        Some((peer_handle, observed_at)) => {
                            if let Ok(peer_key) = make_canonical_key("instagram", None, &peer_handle)
                            {
                                // Owner -> Following
                                raw_edges.push(NormalizedExportEdge {
                                    source_platform: "instagram".to_string(),
                                    source_account_id: owner_platform_id.map(str::to_string),
                                    source_handle: owner_norm.clone(),
                                    source_canonical_key: owner_key.clone(),
                                    target_platform: "instagram".to_string(),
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
                .unwrap_or_else(|| "No valid Instagram export JSON files were loaded.".to_string());
            return Err(format!("Instagram export failed validation: {reason}"));
        }

        if !saw_followers {
            missing_optional_files.push("followers_1.json".to_string());
        }
        if !saw_following {
            missing_optional_files.push("following.json".to_string());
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

fn extract_instagram_entries<'a>(root: &'a Value, wrapper_keys: &[&str]) -> Vec<&'a Value> {
    if let Some(arr) = root.as_array() {
        return arr.iter().collect();
    }
    if let Some(obj) = root.as_object() {
        for key in wrapper_keys {
            if let Some(arr) = obj.get(*key).and_then(Value::as_array) {
                return arr.iter().collect();
            }
        }
        // Fallback: first array value in object
        for val in obj.values() {
            if let Some(arr) = val.as_array() {
                return arr.iter().collect();
            }
        }
    }
    Vec::new()
}

fn parse_ig_entry(entry: &Value, fallback_observed_at: &str) -> Option<(String, String)> {
    let sld_first = entry
        .get("string_list_data")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first());

    let raw_handle = sld_first
        .and_then(|v| v.get("value"))
        .and_then(Value::as_str)
        .or_else(|| entry.get("title").and_then(Value::as_str))
        .or_else(|| entry.get("username").and_then(Value::as_str))?;

    let handle = normalize_handle(raw_handle)?;
    let ts_val = sld_first
        .and_then(|v| v.get("timestamp"))
        .or_else(|| entry.get("timestamp"));
    let observed_at = parse_flexible_timestamp(ts_val, fallback_observed_at);
    Some((handle, observed_at))
}
