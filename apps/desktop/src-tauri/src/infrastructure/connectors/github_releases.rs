use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::domain::DomainError;

const DEFAULT_GITHUB_API_BASE: &str = "https://api.github.com";
const TRUSTED_DOWNLOAD_PREFIX: &str =
    "https://github.com/Zauuuid/ressless-releases/releases/download/";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GithubReleaseDto {
    pub tag_name: String,
    pub name: String,
    pub body: String,
    pub published_at: String,
    pub prerelease: bool,
    pub is_newer: bool,
    pub is_current: bool,
    pub installer_name: Option<String>,
    pub installer_url: Option<String>,
    pub installer_size_bytes: Option<u64>,
    #[serde(default)]
    pub expected_sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgressEvent {
    pub stage: String,
    pub tag_name: Option<String>,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub percent: u8,
}

pub struct GithubReleasesClient {
    base_url: String,
    client: Client,
}

impl GithubReleasesClient {
    pub fn new() -> Result<Self, DomainError> {
        Self::with_base_url(DEFAULT_GITHUB_API_BASE)
    }

    pub fn with_base_url(base_url: impl Into<String>) -> Result<Self, DomainError> {
        let client = Client::builder()
            .timeout(Duration::from_secs(120))
            .user_agent(format!("RessLess-Desktop-Updater/{}", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|_| DomainError::InvalidInput {
                reason: "github_client_init_failed",
            })?;
        Ok(Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            client,
        })
    }

    pub fn list_releases(
        &self,
        repo_slug: &str,
        token_opt: Option<&str>,
        current_version: &str,
    ) -> Result<Vec<GithubReleaseDto>, DomainError> {
        let clean_slug = repo_slug.trim().trim_matches('/');
        if !is_valid_repo_slug(clean_slug) {
            return Err(DomainError::InvalidInput {
                reason: "invalid_github_repo_slug",
            });
        }

        let url = format!("{}/repos/{}/releases?per_page=15", self.base_url, clean_slug);
        let mut req = self
            .client
            .get(&url)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28");
        if let Some(token) = token_opt {
            let trimmed = token.trim();
            if !trimmed.is_empty() {
                req = req.bearer_auth(trimmed);
            }
        }

        let resp = req.send().map_err(|_| DomainError::InvalidInput {
            reason: "github_network_error",
        })?;
        let status = resp.status();
        if status.as_u16() == 401 || status.as_u16() == 403 {
            return Err(DomainError::InvalidInput {
                reason: "github_auth_or_rate_limited",
            });
        }
        if status.as_u16() == 404 {
            return Err(DomainError::InvalidInput {
                reason: "github_repo_not_found",
            });
        }
        if !status.is_success() {
            return Err(DomainError::InvalidInput {
                reason: "github_api_error",
            });
        }

        let arr: Vec<Value> = resp.json().map_err(|_| DomainError::InvalidInput {
            reason: "github_invalid_json",
        })?;

        let current_clean = current_version.trim().trim_start_matches('v');
        let mut releases = Vec::new();
        for item in arr {
            if item.get("draft").and_then(|v| v.as_bool()).unwrap_or(false) {
                continue;
            }
            let tag_name = item
                .get("tag_name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if tag_name.is_empty() {
                continue;
            }
            let name = item
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or(&tag_name)
                .to_string();
            let body = item
                .get("body")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let published_at = item
                .get("published_at")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let prerelease = item
                .get("prerelease")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);

            let (installer_name, installer_url, installer_size_bytes) =
                pick_windows_exe_asset(item.get("assets").and_then(|v| v.as_array()));
            // In-app install is Windows only; elsewhere the release is listed without it.
            let (installer_name, installer_url, installer_size_bytes) = if cfg!(windows) {
                (installer_name, installer_url, installer_size_bytes)
            } else {
                (None, None, None)
            };
            let expected_sha256 = extract_sha256_from_body(&body);

            let tag_clean = tag_name.trim_start_matches('v');
            let is_current = tag_clean == current_clean;
            let is_newer = compare_semver_gt(tag_clean, current_clean);

            releases.push(GithubReleaseDto {
                tag_name,
                name,
                body,
                published_at,
                prerelease,
                is_newer,
                is_current,
                installer_name,
                installer_url,
                installer_size_bytes,
                expected_sha256,
            });
        }

        Ok(releases)
    }

    pub fn download_installer(
        &self,
        download_url: &str,
        filename: &str,
        updates_dir: &Path,
        token_opt: Option<&str>,
    ) -> Result<PathBuf, DomainError> {
        self.download_installer_with_progress(
            download_url,
            filename,
            updates_dir,
            token_opt,
            None,
            |_, _| {},
        )
    }

    pub fn download_installer_with_progress<F>(
        &self,
        download_url: &str,
        filename: &str,
        updates_dir: &Path,
        token_opt: Option<&str>,
        expected_sha256: Option<&str>,
        mut on_progress: F,
    ) -> Result<PathBuf, DomainError>
    where
        F: FnMut(u64, Option<u64>),
    {
        let trimmed_url = download_url.trim();
        if !trimmed_url.starts_with("https://")
            && !trimmed_url.starts_with("http://127.0.0.1")
            && !trimmed_url.starts_with("http://localhost")
        {
            return Err(DomainError::InvalidInput {
                reason: "github_insecure_download_url",
            });
        }

        let safe_name: String = filename
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
            .collect();
        if safe_name.is_empty() || !safe_name.to_ascii_lowercase().ends_with(".exe") {
            return Err(DomainError::InvalidInput {
                reason: "invalid_installer_filename",
            });
        }

        fs::create_dir_all(updates_dir).map_err(|_| DomainError::StorageFailure)?;
        let dest = updates_dir.join(safe_name);

        let mut req = self
            .client
            .get(trimmed_url)
            .header("Accept", "application/octet-stream");
        if let Some(token) = token_opt {
            let trimmed = token.trim();
            if !trimmed.is_empty() {
                req = req.bearer_auth(trimmed);
            }
        }

        let mut resp = req.send().map_err(|_| DomainError::InvalidInput {
            reason: "github_download_failed",
        })?;
        if !resp.status().is_success() {
            return Err(DomainError::InvalidInput {
                reason: "github_download_http_error",
            });
        }

        let total_bytes = resp.content_length();
        let mut buffer = Vec::new();
        if let Some(len) = total_bytes
            && len <= 256 * 1024 * 1024
        {
            buffer.reserve(len as usize);
        }
        let mut hasher = Sha256::new();
        let mut chunk = [0u8; 16 * 1024];
        let mut downloaded: u64 = 0;

        loop {
            let read_n = resp
                .read(&mut chunk)
                .map_err(|_| DomainError::InvalidInput {
                    reason: "github_download_read_failed",
                })?;
            if read_n == 0 {
                break;
            }
            buffer.extend_from_slice(&chunk[..read_n]);
            hasher.update(&chunk[..read_n]);
            downloaded += read_n as u64;
            on_progress(downloaded, total_bytes);
        }

        if buffer.len() < 2 || &buffer[..2] != b"MZ" {
            return Err(DomainError::InvalidInput {
                reason: "invalid_pe_executable",
            });
        }

        if let Some(expected) = expected_sha256.map(str::trim).filter(|s| s.len() == 64) {
            let digest = hasher.finalize();
            let actual_hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
            if !actual_hex.eq_ignore_ascii_case(expected) {
                let _ = fs::remove_file(&dest);
                return Err(DomainError::InvalidInput {
                    reason: "installer_sha256_mismatch",
                });
            }
        }

        fs::write(&dest, &buffer).map_err(|_| DomainError::StorageFailure)?;
        Ok(dest)
    }

    pub fn launch_installer(path: &Path) -> Result<(), DomainError> {
        Command::new(path)
            .spawn()
            .map_err(|_| DomainError::StorageFailure)?;
        Ok(())
    }

    /// Launches the NSIS installer in silent in-place update + auto-relaunch mode (`/S /UPDATE /R`).
    pub fn launch_silent_in_app_update(path: &Path) -> Result<(), DomainError> {
        Command::new(path)
            .args(["/S", "/UPDATE", "/R"])
            .spawn()
            .map_err(|_| DomainError::StorageFailure)?;
        Ok(())
    }
}

/// The webview supplies both values, so they are checked again before anything runs.
pub fn validate_release_download(url: &str, sha256: Option<&str>) -> Result<(), DomainError> {
    if !url.starts_with(TRUSTED_DOWNLOAD_PREFIX) || url.contains("..") || url.contains('%') {
        return Err(DomainError::InvalidInput {
            reason: "github_untrusted_download_url",
        });
    }
    if !sha256.is_some_and(|s| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit())) {
        return Err(DomainError::InvalidInput {
            reason: "installer_sha256_missing",
        });
    }
    Ok(())
}

pub fn extract_sha256_from_body(body: &str) -> Option<String> {
    for line in body.lines() {
        let lower = line.to_ascii_lowercase();
        if !lower.contains("sha256") && !lower.contains("sha-256") {
            continue;
        }
        for token in line.split(|c: char| !c.is_ascii_hexdigit()) {
            if token.len() == 64 {
                return Some(token.to_ascii_lowercase());
            }
        }
    }
    None
}

fn is_valid_repo_slug(slug: &str) -> bool {
    let mut parts = slug.split('/');
    let Some(owner) = parts.next() else {
        return false;
    };
    let Some(repo) = parts.next() else {
        return false;
    };
    if parts.next().is_some() || owner.is_empty() || repo.is_empty() {
        return false;
    }
    let valid_part = |s: &str| {
        s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    valid_part(owner) && valid_part(repo)
}

fn pick_windows_exe_asset(assets: Option<&Vec<Value>>) -> (Option<String>, Option<String>, Option<u64>) {
    let Some(list) = assets else {
        return (None, None, None);
    };
    let mut best: Option<(i32, String, String, Option<u64>)> = None;
    for asset in list {
        let name = asset
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let url = asset
            .get("browser_download_url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let lower = name.to_ascii_lowercase();
        if !lower.ends_with(".exe") || url.is_empty() {
            continue;
        }
        let score = if lower.contains("setup") { 2 } else { 1 };
        let size = asset.get("size").and_then(|v| v.as_u64());
        if best.as_ref().is_none_or(|b| score > b.0) {
            best = Some((score, name, url, size));
        }
    }
    match best {
        Some((_, name, url, size)) => (Some(name), Some(url), size),
        None => (None, None, None),
    }
}

fn parse_semver_triplet(raw: &str) -> Option<(u64, u64, u64)> {
    let core = raw.split('-').next().unwrap_or(raw).trim();
    let mut nums = core.split('.');
    let major = nums.next()?.parse::<u64>().ok()?;
    let minor = nums.next()?.parse::<u64>().ok()?;
    let patch = nums.next()?.parse::<u64>().ok()?;
    Some((major, minor, patch))
}

fn compare_semver_gt(candidate: &str, current: &str) -> bool {
    match (parse_semver_triplet(candidate), parse_semver_triplet(current)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

#[cfg(test)]
mod release_download_tests {
    use super::*;

    #[test]
    fn only_trusted_url_with_checksum_is_accepted() {
        let ok = format!("{TRUSTED_DOWNLOAD_PREFIX}v1.0.0/RessLess_1.0.0_x64-setup.exe");
        let sha = "a".repeat(64);
        assert!(validate_release_download(&ok, Some(&sha)).is_ok());
        assert!(validate_release_download(&ok, None).is_err());
        assert!(validate_release_download(&ok, Some("abc")).is_err());
        assert!(validate_release_download("https://example.com/setup.exe", Some(&sha)).is_err());
        let escape = format!("{TRUSTED_DOWNLOAD_PREFIX}../../x/setup.exe");
        assert!(validate_release_download(&escape, Some(&sha)).is_err());
    }
}
