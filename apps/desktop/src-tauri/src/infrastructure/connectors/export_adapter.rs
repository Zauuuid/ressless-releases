use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use time::format_description::well_known::Rfc3339;
use time::{Month, OffsetDateTime, PrimitiveDateTime, format_description};

use crate::domain::{RelationshipDirection, canonical_account_key};
use crate::infrastructure::security::validate_import_bytes;

#[derive(Debug, Clone)]
pub struct ExportFileInput {
    pub file_name: String,
    pub content: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NormalizedExportEdge {
    pub source_platform: String,
    pub source_account_id: Option<String>,
    pub source_handle: String,
    pub source_canonical_key: String,
    pub target_platform: String,
    pub target_account_id: Option<String>,
    pub target_handle: String,
    pub target_canonical_key: String,
    pub relationship_type: String,
    pub direction: RelationshipDirection,
    pub observed_at: String,
    pub source_file: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExportIssue {
    pub file_name: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub adapter_id: String,
    pub platform: String,
    pub files_loaded: Vec<String>,
    pub missing_optional_files: Vec<String>,
    pub records_accepted: usize,
    pub duplicates_merged: usize,
    pub records_skipped: usize,
    pub is_partial: bool,
    pub warnings: Vec<ExportIssue>,
    pub errors: Vec<ExportIssue>,
}

#[derive(Debug, Clone)]
pub struct ParsedExportBundle {
    pub edges: Vec<NormalizedExportEdge>,
    pub report: ImportReport,
}

pub trait ExportAdapter: Send + Sync {
    fn adapter_id(&self) -> &'static str;
    fn platform(&self) -> &'static str;
    fn parse_export(
        &self,
        owner_handle: &str,
        owner_platform_id: Option<&str>,
        files: &[ExportFileInput],
        fallback_observed_at: &str,
    ) -> Result<ParsedExportBundle, String>;
}

pub fn base_file_name_lower(path_or_name: &str) -> String {
    path_or_name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(path_or_name)
        .trim()
        .to_ascii_lowercase()
}

pub fn normalize_handle(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_start_matches('@').to_ascii_lowercase();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

/// Validates file size, extension, UTF-8, and JSON nesting depth before parsing.
pub fn validate_export_json_file(file: &ExportFileInput) -> Result<&str, String> {
    let summary =
        validate_import_bytes(&file.file_name, &file.content).map_err(|e| e.to_string())?;
    if summary.format != "json" {
        return Err(format!(
            "Unsupported export format '{}' for '{}'; expected JSON.",
            summary.format, file.file_name
        ));
    }
    std::str::from_utf8(&file.content)
        .map_err(|_| format!("File '{}' is not valid UTF-8.", file.file_name))
}

/// Parses Unix seconds, Unix milliseconds, RFC3339, or `"YYYY-MM-DD HH:MM:SS"` UTC timestamps.
pub fn parse_flexible_timestamp(val: Option<&serde_json::Value>, fallback_rfc3339: &str) -> String {
    let Some(v) = val else {
        return fallback_rfc3339.to_string();
    };

    if let Some(num) = v.as_i64() {
        return unix_number_to_rfc3339(num).unwrap_or_else(|| fallback_rfc3339.to_string());
    }

    if let Some(s) = v.as_str() {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            return fallback_rfc3339.to_string();
        }
        if let Ok(num) = trimmed.parse::<i64>() {
            return unix_number_to_rfc3339(num).unwrap_or_else(|| fallback_rfc3339.to_string());
        }
        if OffsetDateTime::parse(trimmed, &Rfc3339).is_ok() {
            return trimmed.to_string();
        }
        if let Ok(fmt) =
            format_description::parse_borrowed::<2>("[year]-[month]-[day] [hour]:[minute]:[second]")
            && let Ok(pdt) = PrimitiveDateTime::parse(trimmed, &fmt)
        {
            return pdt
                .assume_utc()
                .format(&Rfc3339)
                .unwrap_or_else(|_| fallback_rfc3339.to_string());
        }
        // Also accept ISO without Z (e.g. "2026-12-20T12:00:00")
        if let Ok(fmt) = format_description::parse_borrowed::<2>(
            "[year]-[month]-[day]T[hour]:[minute]:[second]",
        ) && let Ok(pdt) = PrimitiveDateTime::parse(trimmed, &fmt)
        {
            return pdt
                .assume_utc()
                .format(&Rfc3339)
                .unwrap_or_else(|_| fallback_rfc3339.to_string());
        }
    }

    fallback_rfc3339.to_string()
}

fn unix_number_to_rfc3339(raw: i64) -> Option<String> {
    if raw <= 0 {
        return None;
    }
    // Treat > 10_000_000_000 as milliseconds
    let secs = if raw > 10_000_000_000 {
        raw / 1000
    } else {
        raw
    };
    let dt = OffsetDateTime::from_unix_timestamp(secs).ok()?;
    if dt.year() < 2005 || (dt.year() == 2005 && dt.month() == Month::January) {
        return None;
    }
    dt.format(&Rfc3339).ok()
}

/// Deduplicates normalized edges by `(source_canonical_key, target_canonical_key, relationship_type, direction)`,
/// retaining the latest `observed_at` timestamp. Returns `(unique_edges, duplicates_merged)`.
pub fn deduplicate_edges(edges: Vec<NormalizedExportEdge>) -> (Vec<NormalizedExportEdge>, usize) {
    let mut map: HashMap<(String, String, String, &'static str), NormalizedExportEdge> =
        HashMap::new();
    let mut order: Vec<(String, String, String, &'static str)> = Vec::new();
    let mut merged = 0usize;

    for edge in edges {
        let key = (
            edge.source_canonical_key.clone(),
            edge.target_canonical_key.clone(),
            edge.relationship_type.clone(),
            edge.direction.as_str(),
        );
        if let Some(existing) = map.get_mut(&key) {
            merged += 1;
            if edge.observed_at > existing.observed_at {
                existing.observed_at = edge.observed_at;
            }
        } else {
            order.push(key.clone());
            map.insert(key, edge);
        }
    }

    let unique = order
        .into_iter()
        .filter_map(|k| map.remove(&k))
        .collect();
    (unique, merged)
}

pub fn make_canonical_key(platform: &str, pid: Option<&str>, handle: &str) -> Result<String, String> {
    canonical_account_key(platform, pid, Some(handle)).map_err(|e| e.to_string())
}
