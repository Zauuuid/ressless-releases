use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::domain::DomainError;

pub const MAX_IMPORT_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_JSON_DEPTH: usize = 32;

/// OS-protected secret storage abstraction.
/// Secrets must never be stored in plaintext inside `app_settings` or config files.
pub trait SecretStore: Send + Sync {
    fn set_secret(&self, key: &str, value: &str) -> Result<(), DomainError>;
    fn get_secret(&self, key: &str) -> Result<Option<String>, DomainError>;
    fn delete_secret(&self, key: &str) -> Result<bool, DomainError>;
}

/// Deterministic in-memory secret store for automated unit & integration tests.
#[derive(Default)]
pub struct InMemorySecretStore {
    entries: Mutex<HashMap<String, String>>,
}

impl InMemorySecretStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SecretStore for InMemorySecretStore {
    fn set_secret(&self, key: &str, value: &str) -> Result<(), DomainError> {
        validate_secret_key(key)?;
        let mut guard = self.entries.lock().map_err(|_| DomainError::StorageFailure)?;
        guard.insert(key.to_string(), value.to_string());
        Ok(())
    }

    fn get_secret(&self, key: &str) -> Result<Option<String>, DomainError> {
        validate_secret_key(key)?;
        let guard = self.entries.lock().map_err(|_| DomainError::StorageFailure)?;
        Ok(guard.get(key).cloned())
    }

    fn delete_secret(&self, key: &str) -> Result<bool, DomainError> {
        validate_secret_key(key)?;
        let mut guard = self.entries.lock().map_err(|_| DomainError::StorageFailure)?;
        Ok(guard.remove(key).is_some())
    }
}

/// Native OS secret store backed by Windows Credential Manager (`CredWriteW` / `CredReadW` / `CredDeleteW`).
#[derive(Default)]
pub struct OsSecretStore;

impl OsSecretStore {
    fn target_name(key: &str) -> Result<String, DomainError> {
        validate_secret_key(key)?;
        Ok(format!("ressless:{key}"))
    }
}

#[cfg(target_os = "windows")]
impl SecretStore for OsSecretStore {
    fn set_secret(&self, key: &str, value: &str) -> Result<(), DomainError> {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use std::ptr;

        #[repr(C)]
        struct CredentialW {
            flags: u32,
            cred_type: u32,
            target_name: *mut u16,
            comment: *mut u16,
            last_written: [u32; 2],
            credential_blob_size: u32,
            credential_blob: *mut u8,
            persist: u32,
            attribute_count: u32,
            attributes: *mut std::ffi::c_void,
            target_alias: *mut u16,
            user_name: *mut u16,
        }

        #[link(name = "advapi32")]
        unsafe extern "system" {
            fn CredWriteW(credential: *const CredentialW, flags: u32) -> i32;
        }

        const CRED_TYPE_GENERIC: u32 = 1;
        const CRED_PERSIST_LOCAL_MACHINE: u32 = 2;

        let target = Self::target_name(key)?;
        let mut wide_target: Vec<u16> = OsStr::new(&target)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut wide_user: Vec<u16> = OsStr::new("ressless_local_user")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut blob = value.as_bytes().to_vec();

        let cred = CredentialW {
            flags: 0,
            cred_type: CRED_TYPE_GENERIC,
            target_name: wide_target.as_mut_ptr(),
            comment: ptr::null_mut(),
            last_written: [0, 0],
            credential_blob_size: u32::try_from(blob.len())
                .map_err(|_| DomainError::InvalidInput { reason: "secret too large" })?,
            credential_blob: blob.as_mut_ptr(),
            persist: CRED_PERSIST_LOCAL_MACHINE,
            attribute_count: 0,
            attributes: ptr::null_mut(),
            target_alias: ptr::null_mut(),
            user_name: wide_user.as_mut_ptr(),
        };

        let ok = unsafe { CredWriteW(&cred, 0) };
        if ok != 0 {
            Ok(())
        } else {
            Err(DomainError::StorageFailure)
        }
    }

    fn get_secret(&self, key: &str) -> Result<Option<String>, DomainError> {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use std::ptr;

        #[repr(C)]
        struct CredentialW {
            flags: u32,
            cred_type: u32,
            target_name: *mut u16,
            comment: *mut u16,
            last_written: [u32; 2],
            credential_blob_size: u32,
            credential_blob: *mut u8,
            persist: u32,
            attribute_count: u32,
            attributes: *mut std::ffi::c_void,
            target_alias: *mut u16,
            user_name: *mut u16,
        }

        #[link(name = "advapi32")]
        unsafe extern "system" {
            fn CredReadW(
                target_name: *const u16,
                cred_type: u32,
                flags: u32,
                credential: *mut *mut CredentialW,
            ) -> i32;
            fn CredFree(buffer: *mut std::ffi::c_void);
        }

        const CRED_TYPE_GENERIC: u32 = 1;

        let target = Self::target_name(key)?;
        let wide_target: Vec<u16> = OsStr::new(&target)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut cred_ptr: *mut CredentialW = ptr::null_mut();

        let ok = unsafe { CredReadW(wide_target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut cred_ptr) };
        if ok == 0 || cred_ptr.is_null() {
            return Ok(None);
        }

        let result = unsafe {
            let cred = &*cred_ptr;
            if cred.credential_blob.is_null() || cred.credential_blob_size == 0 {
                Ok(Some(String::new()))
            } else {
                let slice =
                    std::slice::from_raw_parts(cred.credential_blob, cred.credential_blob_size as usize);
                String::from_utf8(slice.to_vec())
                    .map(Some)
                    .map_err(|_| DomainError::StorageFailure)
            }
        };
        unsafe { CredFree(cred_ptr.cast()) };
        result
    }

    fn delete_secret(&self, key: &str) -> Result<bool, DomainError> {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;

        #[link(name = "advapi32")]
        unsafe extern "system" {
            fn CredDeleteW(target_name: *const u16, cred_type: u32, flags: u32) -> i32;
        }

        const CRED_TYPE_GENERIC: u32 = 1;
        let target = Self::target_name(key)?;
        let wide_target: Vec<u16> = OsStr::new(&target)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let ok = unsafe { CredDeleteW(wide_target.as_ptr(), CRED_TYPE_GENERIC, 0) };
        Ok(ok != 0)
    }
}

/// macOS Keychain and Linux Secret Service.
#[cfg(not(target_os = "windows"))]
impl SecretStore for OsSecretStore {
    fn set_secret(&self, key: &str, value: &str) -> Result<(), DomainError> {
        Self::entry(key)?
            .set_password(value)
            .map_err(|_| DomainError::StorageFailure)
    }

    fn get_secret(&self, key: &str) -> Result<Option<String>, DomainError> {
        match Self::entry(key)?.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err(DomainError::StorageFailure),
        }
    }

    fn delete_secret(&self, key: &str) -> Result<bool, DomainError> {
        match Self::entry(key)?.delete_credential() {
            Ok(()) => Ok(true),
            Err(keyring::Error::NoEntry) => Ok(false),
            Err(_) => Err(DomainError::StorageFailure),
        }
    }
}

#[cfg(not(target_os = "windows"))]
impl OsSecretStore {
    fn entry(key: &str) -> Result<keyring::Entry, DomainError> {
        keyring::Entry::new("ressless", &Self::target_name(key)?)
            .map_err(|_| DomainError::StorageFailure)
    }
}

fn validate_secret_key(key: &str) -> Result<(), DomainError> {
    if key.is_empty()
        || key.len() > 128
        || !key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
    {
        return Err(DomainError::InvalidInput {
            reason: "secret key must be 1-128 safe ASCII characters",
        });
    }
    Ok(())
}

/// Redacts bearer tokens, cookies, API keys, and passwords from diagnostic or audit strings.
pub fn redact_sensitive_text(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    for line in input.split_inclusive('\n') {
        let lower = line.to_ascii_lowercase();
        if lower.contains("bearer ")
            || lower.contains("authorization:")
            || lower.contains("cookie:")
            || lower.contains("set-cookie:")
            || lower.contains("sessionid=")
            || lower.contains("password=")
            || lower.contains("api_key=")
            || lower.contains("access_token=")
            || lower.contains("refresh_token=")
        {
            if let Some((prefix, _)) = line.split_once([':', '=']) {
                output.push_str(prefix);
                output.push_str("=[REDACTED]");
                if line.ends_with('\n') {
                    output.push('\n');
                }
            } else {
                output.push_str("[REDACTED]");
                if line.ends_with('\n') {
                    output.push('\n');
                }
            }
        } else {
            output.push_str(line);
        }
    }
    output
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImportValidationSummary {
    pub file_name: String,
    pub format: String,
    pub byte_size: usize,
    pub sha256: String,
    pub formula_cells_neutralized: usize,
}

/// Validates an on-disk import file defensively before parsing.
pub fn validate_import_file(path: &Path) -> Result<ImportValidationSummary, DomainError> {
    let path_str = path.to_string_lossy();
    if path_str.starts_with(r"\\") || path_str.starts_with("//") {
        return Err(DomainError::UnsupportedDatabasePath);
    }

    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or(DomainError::InvalidInput {
            reason: "missing import filename",
        })?;

    let meta = fs::metadata(path).map_err(|_| DomainError::StorageFailure)?;
    if meta.len() > MAX_IMPORT_BYTES as u64 {
        return Err(DomainError::InvalidInput {
            reason: "import file exceeds 5 MiB limit",
        });
    }

    let bytes = fs::read(path).map_err(|_| DomainError::StorageFailure)?;
    validate_import_bytes(file_name, &bytes)
}

/// Validates import payload type, size, UTF-8 text, JSON nesting depth, and CSV formula cells.
pub fn validate_import_bytes(
    file_name: &str,
    bytes: &[u8],
) -> Result<ImportValidationSummary, DomainError> {
    if file_name.is_empty()
        || file_name.contains("..")
        || file_name.contains('/')
        || file_name.contains('\\')
        || file_name.contains('\0')
    {
        return Err(DomainError::InvalidInput {
            reason: "unsafe import filename",
        });
    }

    if bytes.is_empty() || bytes.len() > MAX_IMPORT_BYTES {
        return Err(DomainError::InvalidInput {
            reason: "import payload must be between 1 byte and 5 MiB",
        });
    }

    if bytes.contains(&0) {
        return Err(DomainError::InvalidInput {
            reason: "binary NUL bytes are not allowed in text imports",
        });
    }

    let text = std::str::from_utf8(bytes).map_err(|_| DomainError::InvalidInput {
        reason: "import payload must be valid UTF-8 text",
    })?;

    let lower = file_name.to_ascii_lowercase();
    let (format, formula_cells_neutralized) = if lower.ends_with(".json") {
        let parsed: serde_json::Value =
            serde_json::from_str(text).map_err(|_| DomainError::InvalidInput {
                reason: "malformed JSON import payload",
            })?;
        if json_depth(&parsed) > MAX_JSON_DEPTH {
            return Err(DomainError::InvalidInput {
                reason: "JSON nesting depth exceeds safe limit",
            });
        }
        ("json".to_string(), 0)
    } else if lower.ends_with(".csv") {
        let mut neutralized = 0_usize;
        for line in text.lines() {
            for cell in line.split(',') {
                let sanitized = sanitize_csv_cell(cell);
                if sanitized != cell.trim() {
                    neutralized += 1;
                }
            }
        }
        ("csv".to_string(), neutralized)
    } else {
        return Err(DomainError::InvalidInput {
            reason: "only .csv and .json imports are supported",
        });
    };

    Ok(ImportValidationSummary {
        file_name: file_name.to_string(),
        format,
        byte_size: bytes.len(),
        sha256: sha256_bytes(bytes),
        formula_cells_neutralized,
    })
}

/// Neutralizes spreadsheet formula injection prefixes (`=`, `+`, `-`, `@`, tab, CR).
pub fn sanitize_csv_cell(cell: &str) -> String {
    let trimmed = cell.trim();
    if trimmed.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{trimmed}")
    } else {
        trimmed.to_string()
    }
}

fn json_depth(value: &serde_json::Value) -> usize {
    match value {
        serde_json::Value::Array(items) => {
            1 + items.iter().map(json_depth).max().unwrap_or(0)
        }
        serde_json::Value::Object(map) => {
            1 + map.values().map(json_depth).max().unwrap_or(0)
        }
        _ => 1,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateManifest {
    pub version: String,
    pub download_url: String,
    pub sha256: String,
}

/// Verifies an update artifact before installation: HTTPS source, strict SemVer upgrade, and SHA-256 match.
pub fn verify_update_artifact(
    manifest: &UpdateManifest,
    current_version: &str,
    artifact_bytes: &[u8],
) -> Result<(), DomainError> {
    if !manifest.download_url.starts_with("https://") {
        return Err(DomainError::InvalidInput {
            reason: "update download URL must use HTTPS",
        });
    }

    let next_ver = parse_semver_triplet(&manifest.version)?;
    let curr_ver = parse_semver_triplet(current_version)?;
    if next_ver <= curr_ver {
        return Err(DomainError::InvalidInput {
            reason: "update version must be strictly newer than current version",
        });
    }

    let expected = manifest.sha256.trim().to_ascii_lowercase();
    let actual = sha256_bytes(artifact_bytes);
    if expected != actual {
        return Err(DomainError::IntegrityCheckFailed);
    }

    Ok(())
}

fn parse_semver_triplet(version: &str) -> Result<(u64, u64, u64), DomainError> {
    let core = version.trim().trim_start_matches('v').split('-').next().unwrap_or("");
    let mut parts = core.split('.');
    let major = parts
        .next()
        .and_then(|p| p.parse::<u64>().ok())
        .ok_or(DomainError::InvalidInput {
            reason: "invalid semver major",
        })?;
    let minor = parts
        .next()
        .and_then(|p| p.parse::<u64>().ok())
        .ok_or(DomainError::InvalidInput {
            reason: "invalid semver minor",
        })?;
    let patch = parts
        .next()
        .and_then(|p| p.parse::<u64>().ok())
        .ok_or(DomainError::InvalidInput {
            reason: "invalid semver patch",
        })?;
    if parts.next().is_some() {
        return Err(DomainError::InvalidInput {
            reason: "invalid semver format",
        });
    }
    Ok((major, minor, patch))
}

fn sha256_bytes(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(64);
    for byte in digest.as_slice() {
        let _ = write!(&mut hex, "{byte:02x}");
    }
    format!("sha256:{hex}")
}
