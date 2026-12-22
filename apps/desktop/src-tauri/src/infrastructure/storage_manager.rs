use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::write::GzEncoder;
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::domain::{
    AuditEvent, AuditRepository, DomainError, EvidenceService, new_id, now_utc_rfc3339,
};
use crate::infrastructure::database::Database;

/// Minimum extra headroom required alongside 2x DB size before running explicit VACUUM.
const COMPACTION_HEADROOM_BYTES: u64 = 4 * 1024 * 1024;

/// Separates local storage into distinct directories so disposable cache,
/// backups, and compressed exports never mix with canonical SQLite knowledge.
#[derive(Debug, Clone)]
pub struct StorageLayout {
    pub base_dir: PathBuf,
    pub db_path: PathBuf,
    pub cache_dir: PathBuf,
    pub backups_dir: PathBuf,
    pub exports_dir: PathBuf,
}

impl StorageLayout {
    pub fn from_data_dir(base_dir: impl AsRef<Path>) -> Result<Self, DomainError> {
        let base = base_dir.as_ref().to_path_buf();
        if is_unc_or_network(&base) {
            return Err(DomainError::UnsupportedDatabasePath);
        }

        let db_path = base.join("ressless.sqlite");
        let cache_dir = base.join("cache");
        let backups_dir = base.join("backups");
        let exports_dir = base.join("exports");

        for dir in [&base, &cache_dir, &backups_dir, &exports_dir] {
            fs::create_dir_all(dir).map_err(|_| DomainError::StorageFailure)?;
        }

        Ok(Self {
            base_dir: base,
            db_path,
            cache_dir,
            backups_dir,
            exports_dir,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StorageUsageReport {
    pub canonical_db_bytes: u64,
    pub wal_bytes: u64,
    pub cache_bytes: u64,
    pub backups_bytes: u64,
    pub exports_bytes: u64,
    pub total_bytes: u64,
    pub investigations_count: usize,
    pub subjects_count: usize,
    pub accounts_count: usize,
    pub relationships_count: usize,
    pub snapshots_count: usize,
    pub evidence_items_count: usize,
    pub audit_events_count: usize,
    pub journal_mode: String,
    pub sqlite_version: String,
    pub integrity_ok: bool,
    pub backup_count: usize,
    pub export_count: usize,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CleanupScope {
    DisposableCacheOnly,
    OldExports { keep_latest: usize },
    OldBackups { keep_latest: usize },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CleanupResult {
    pub scope: CleanupScope,
    pub files_removed: usize,
    pub bytes_freed: u64,
    pub canonical_untouched: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BackupRecord {
    pub id: String,
    pub file_name: String,
    pub path: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub created_at: String,
    pub integrity_verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CompactionResult {
    pub before_bytes: u64,
    pub after_bytes: u64,
    pub reclaimed_bytes: u64,
    pub backup_file_name: String,
    pub integrity_verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CompressedExportResult {
    pub file_name: String,
    pub path: String,
    pub uncompressed_bytes: u64,
    pub compressed_bytes: u64,
    pub sha256: String,
}

pub fn get_storage_usage(
    db: &Database,
    layout: &StorageLayout,
) -> Result<StorageUsageReport, DomainError> {
    let db_file = db.path().unwrap_or(&layout.db_path);
    let canonical_db_bytes = file_len_or_zero(db_file);
    let wal_path = PathBuf::from(format!("{}-wal", db_file.display()));
    let shm_path = PathBuf::from(format!("{}-shm", db_file.display()));
    let wal_bytes = file_len_or_zero(&wal_path) + file_len_or_zero(&shm_path);

    let (cache_bytes, _) = dir_size_and_count(&layout.cache_dir, None)?;
    let (backups_bytes, backup_count) = dir_size_and_count(&layout.backups_dir, Some("sqlite"))?;
    let (exports_bytes, export_count) = dir_size_and_count(&layout.exports_dir, Some("gz"))?;

    let counts = db.table_row_counts()?;
    let journal_mode = db.journal_mode()?;
    let sqlite_version = db.sqlite_version()?;
    let integrity_ok = db.verify_integrity().is_ok();

    let total_bytes = canonical_db_bytes + wal_bytes + cache_bytes + backups_bytes + exports_bytes;

    Ok(StorageUsageReport {
        canonical_db_bytes,
        wal_bytes,
        cache_bytes,
        backups_bytes,
        exports_bytes,
        total_bytes,
        investigations_count: counts.investigations,
        subjects_count: counts.subjects,
        accounts_count: counts.accounts,
        relationships_count: counts.relationships,
        snapshots_count: counts.snapshots,
        evidence_items_count: counts.evidence_items,
        audit_events_count: counts.audit_events,
        journal_mode,
        sqlite_version,
        integrity_ok,
        backup_count,
        export_count,
    })
}

/// Safely cleans disposable cache or pruned old exports/backups.
/// Never touches canonical SQLite tables, snapshots, or evidence items.
pub fn cleanup_storage(
    db: &Database,
    layout: &StorageLayout,
    scope: CleanupScope,
    actor: &str,
) -> Result<CleanupResult, DomainError> {
    let (files_removed, bytes_freed) = match scope {
        CleanupScope::DisposableCacheOnly => clear_directory_contents(&layout.cache_dir)?,
        CleanupScope::OldExports { keep_latest } => {
            prune_oldest_files(&layout.exports_dir, Some("gz"), keep_latest)?
        }
        CleanupScope::OldBackups { keep_latest } => {
            prune_oldest_backups(&layout.backups_dir, keep_latest)?
        }
    };

    record_storage_audit(
        db,
        actor,
        "storage_cleanup",
        format!(
            "scope={:?},files_removed={},bytes_freed={}",
            scope, files_removed, bytes_freed
        ),
    )?;

    Ok(CleanupResult {
        scope,
        files_removed,
        bytes_freed,
        canonical_untouched: true,
    })
}

pub fn create_verified_backup(
    db: &Database,
    layout: &StorageLayout,
    actor: &str,
) -> Result<BackupRecord, DomainError> {
    fs::create_dir_all(&layout.backups_dir).map_err(|_| DomainError::BackupFailure)?;
    let id = new_id();
    let created_at = now_utc_rfc3339()?;
    let safe_stamp = created_at.replace(':', "-");
    let file_name = format!("ressless-backup-{safe_stamp}-{}.sqlite", &id[..8]);
    let dest_path = layout.backups_dir.join(&file_name);

    db.backup_to(&dest_path)?;

    let integrity_verified = verify_sqlite_file(&dest_path).is_ok();
    if !integrity_verified {
        let _ = fs::remove_file(&dest_path);
        return Err(DomainError::IntegrityCheckFailed);
    }

    let size_bytes = file_len_or_zero(&dest_path);
    let sha256 = sha256_file(&dest_path)?;

    let record = BackupRecord {
        id,
        file_name: file_name.clone(),
        path: dest_path.to_string_lossy().to_string(),
        size_bytes,
        sha256,
        created_at,
        integrity_verified,
    };

    let meta_path = layout.backups_dir.join(format!("{file_name}.meta.json"));
    let meta_json =
        serde_json::to_string_pretty(&record).map_err(|_| DomainError::BackupFailure)?;
    fs::write(&meta_path, meta_json).map_err(|_| DomainError::BackupFailure)?;

    record_storage_audit(
        db,
        actor,
        "backup_created",
        format!("file={file_name},bytes={size_bytes}"),
    )?;

    Ok(record)
}

pub fn list_backups(layout: &StorageLayout) -> Result<Vec<BackupRecord>, DomainError> {
    if !layout.backups_dir.exists() {
        return Ok(Vec::new());
    }

    let mut records = Vec::new();
    let entries = fs::read_dir(&layout.backups_dir).map_err(|_| DomainError::StorageFailure)?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("sqlite") {
            continue;
        }
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string();
        let meta_path = layout.backups_dir.join(format!("{file_name}.meta.json"));
        if let Ok(raw) = fs::read_to_string(&meta_path)
            && let Ok(parsed) = serde_json::from_str::<BackupRecord>(&raw)
        {
            records.push(parsed);
            continue;
        }

        let size_bytes = file_len_or_zero(&path);
        let sha256 = sha256_file(&path).unwrap_or_default();
        records.push(BackupRecord {
            id: file_name.clone(),
            file_name,
            path: path.to_string_lossy().to_string(),
            size_bytes,
            sha256,
            created_at: String::new(),
            integrity_verified: verify_sqlite_file(&path).is_ok(),
        });
    }

    records.sort_by(|a, b| b.created_at.cmp(&a.created_at).then_with(|| b.file_name.cmp(&a.file_name)));
    Ok(records)
}

pub fn restore_verified_backup(
    db: &Database,
    layout: &StorageLayout,
    backup_file_name: &str,
    actor: &str,
) -> Result<BackupRecord, DomainError> {
    validate_safe_filename(backup_file_name)?;
    let backup_path = layout.backups_dir.join(backup_file_name);
    if !backup_path.exists() {
        return Err(DomainError::BackupFailure);
    }

    let meta_path = layout
        .backups_dir
        .join(format!("{backup_file_name}.meta.json"));
    let actual_sha = sha256_file(&backup_path)?;
    if let Ok(raw) = fs::read_to_string(&meta_path)
        && let Ok(meta) = serde_json::from_str::<BackupRecord>(&raw)
        && !meta.sha256.is_empty()
        && meta.sha256 != actual_sha
    {
        return Err(DomainError::IntegrityCheckFailed);
    }

    verify_sqlite_file(&backup_path)?;

    // Always create a safety backup before overwriting live canonical state.
    let _safety_backup = create_verified_backup(db, layout, actor)?;
    db.restore_from(&backup_path)?;

    record_storage_audit(
        db,
        actor,
        "backup_restored",
        format!("restored_from={backup_file_name}"),
    )?;

    Ok(BackupRecord {
        id: backup_file_name.to_string(),
        file_name: backup_file_name.to_string(),
        path: backup_path.to_string_lossy().to_string(),
        size_bytes: file_len_or_zero(&backup_path),
        sha256: actual_sha,
        created_at: now_utc_rfc3339()?,
        integrity_verified: true,
    })
}

/// Explicit-only compaction: verifies local non-UNC path, runs free-space preflight,
/// creates a verified pre-compaction backup, then runs WAL truncate checkpoint + VACUUM.
pub fn compact_database_explicit(
    db: &Database,
    layout: &StorageLayout,
    actor: &str,
    available_free_bytes_override: Option<u64>,
) -> Result<CompactionResult, DomainError> {
    let db_file = db.path().unwrap_or(&layout.db_path);
    if is_unc_or_network(db_file) {
        return Err(DomainError::UnsupportedDatabasePath);
    }

    let before_db_bytes = file_len_or_zero(db_file);
    let wal_path = PathBuf::from(format!("{}-wal", db_file.display()));
    let before_wal_bytes = file_len_or_zero(&wal_path);
    let before_bytes = before_db_bytes + before_wal_bytes;

    let required_bytes = before_bytes
        .saturating_mul(2)
        .saturating_add(COMPACTION_HEADROOM_BYTES);

    let available_bytes = match available_free_bytes_override {
        Some(v) => v,
        None => query_available_disk_bytes(&layout.base_dir).unwrap_or(required_bytes),
    };

    if available_bytes < required_bytes {
        return Err(DomainError::StorageFailure);
    }

    let pre_backup = create_verified_backup(db, layout, actor)?;
    db.wal_checkpoint_and_vacuum()?;
    let integrity_verified = db.verify_integrity().is_ok();

    let after_bytes = file_len_or_zero(db_file) + file_len_or_zero(&wal_path);
    let reclaimed_bytes = before_bytes.saturating_sub(after_bytes);

    record_storage_audit(
        db,
        actor,
        "database_compacted",
        format!(
            "before={},after={},reclaimed={},backup={}",
            before_bytes, after_bytes, reclaimed_bytes, pre_backup.file_name
        ),
    )?;

    Ok(CompactionResult {
        before_bytes,
        after_bytes,
        reclaimed_bytes,
        backup_file_name: pre_backup.file_name,
        integrity_verified,
    })
}

pub fn write_compressed_export(
    db: &Database,
    layout: &StorageLayout,
    investigation_id: &str,
    actor: &str,
) -> Result<CompressedExportResult, DomainError> {
    fs::create_dir_all(&layout.exports_dir).map_err(|_| DomainError::StorageFailure)?;
    let now = now_utc_rfc3339()?;
    let envelope = EvidenceService::build_investigation_export(db, investigation_id, actor, &now)?;
    let json_bytes = serde_json::to_vec_pretty(&envelope).map_err(|_| DomainError::StorageFailure)?;
    let uncompressed_bytes = json_bytes.len() as u64;

    let safe_stamp = now.replace(':', "-");
    let file_name = format!("ressless-export-{investigation_id}-{safe_stamp}.json.gz");
    let dest_path = layout.exports_dir.join(&file_name);

    {
        let file = File::create(&dest_path).map_err(|_| DomainError::StorageFailure)?;
        let mut encoder = GzEncoder::new(file, Compression::default());
        encoder
            .write_all(&json_bytes)
            .map_err(|_| DomainError::StorageFailure)?;
        encoder.finish().map_err(|_| DomainError::StorageFailure)?;
    }

    let compressed_bytes = file_len_or_zero(&dest_path);
    let sha256 = sha256_file(&dest_path)?;

    record_storage_audit(
        db,
        actor,
        "compressed_export_written",
        format!("file={file_name},compressed_bytes={compressed_bytes}"),
    )?;

    Ok(CompressedExportResult {
        file_name,
        path: dest_path.to_string_lossy().to_string(),
        uncompressed_bytes,
        compressed_bytes,
        sha256,
    })
}

fn verify_sqlite_file(path: &Path) -> Result<(), DomainError> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|_| DomainError::IntegrityCheckFailed)?;

    let check: String = conn
        .pragma_query_value(None, "integrity_check", |row| row.get(0))
        .map_err(|_| DomainError::IntegrityCheckFailed)?;
    if !check.eq_ignore_ascii_case("ok") {
        return Err(DomainError::IntegrityCheckFailed);
    }

    let user_version: i64 = conn
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|_| DomainError::IntegrityCheckFailed)?;
    if user_version < 1 {
        return Err(DomainError::IntegrityCheckFailed);
    }

    Ok(())
}

fn sha256_file(path: &Path) -> Result<String, DomainError> {
    use std::fmt::Write as _;

    let mut file = File::open(path).map_err(|_| DomainError::StorageFailure)?;
    let mut hasher = Sha256::new();
    let mut buf = [0_u8; 8192];
    loop {
        let read = file.read(&mut buf).map_err(|_| DomainError::StorageFailure)?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for byte in digest.as_slice() {
        let _ = write!(&mut hex, "{byte:02x}");
    }
    Ok(format!("sha256:{hex}"))
}

fn file_len_or_zero(path: &Path) -> u64 {
    fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

fn dir_size_and_count(dir: &Path, extension: Option<&str>) -> Result<(u64, usize), DomainError> {
    if !dir.exists() {
        return Ok((0, 0));
    }
    let mut total_bytes = 0_u64;
    let mut count = 0_usize;
    let entries = fs::read_dir(dir).map_err(|_| DomainError::StorageFailure)?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let (sub_bytes, sub_count) = dir_size_and_count(&path, extension)?;
            total_bytes = total_bytes.saturating_add(sub_bytes);
            count += sub_count;
        } else if path.is_file() {
            let matches = match extension {
                Some(ext) => path.extension().and_then(|e| e.to_str()) == Some(ext),
                None => true,
            };
            if matches {
                count += 1;
            }
            total_bytes = total_bytes.saturating_add(file_len_or_zero(&path));
        }
    }
    Ok((total_bytes, count))
}

fn clear_directory_contents(dir: &Path) -> Result<(usize, u64), DomainError> {
    if !dir.exists() {
        return Ok((0, 0));
    }
    let mut removed = 0_usize;
    let mut freed = 0_u64;
    let entries = fs::read_dir(dir).map_err(|_| DomainError::StorageFailure)?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let (sub_bytes, _) = dir_size_and_count(&path, None)?;
            fs::remove_dir_all(&path).map_err(|_| DomainError::StorageFailure)?;
            removed += 1;
            freed = freed.saturating_add(sub_bytes);
        } else if path.is_file() {
            let len = file_len_or_zero(&path);
            fs::remove_file(&path).map_err(|_| DomainError::StorageFailure)?;
            removed += 1;
            freed = freed.saturating_add(len);
        }
    }
    Ok((removed, freed))
}

fn prune_oldest_files(
    dir: &Path,
    extension: Option<&str>,
    keep_latest: usize,
) -> Result<(usize, u64), DomainError> {
    if !dir.exists() {
        return Ok((0, 0));
    }
    let mut files: Vec<(PathBuf, u64)> = Vec::new();
    let entries = fs::read_dir(dir).map_err(|_| DomainError::StorageFailure)?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            let matches = match extension {
                Some(ext) => path.extension().and_then(|e| e.to_str()) == Some(ext),
                None => true,
            };
            if matches {
                files.push((path.clone(), file_len_or_zero(&path)));
            }
        }
    }
    files.sort_by(|a, b| b.0.file_name().cmp(&a.0.file_name()));
    let mut removed = 0_usize;
    let mut freed = 0_u64;
    for (path, len) in files.into_iter().skip(keep_latest) {
        fs::remove_file(&path).map_err(|_| DomainError::StorageFailure)?;
        removed += 1;
        freed = freed.saturating_add(len);
    }
    Ok((removed, freed))
}

fn prune_oldest_backups(dir: &Path, keep_latest: usize) -> Result<(usize, u64), DomainError> {
    if !dir.exists() {
        return Ok((0, 0));
    }
    let mut backups: Vec<(PathBuf, u64)> = Vec::new();
    let entries = fs::read_dir(dir).map_err(|_| DomainError::StorageFailure)?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("sqlite") {
            backups.push((path.clone(), file_len_or_zero(&path)));
        }
    }
    backups.sort_by(|a, b| b.0.file_name().cmp(&a.0.file_name()));
    let mut removed = 0_usize;
    let mut freed = 0_u64;
    for (path, len) in backups.into_iter().skip(keep_latest) {
        fs::remove_file(&path).map_err(|_| DomainError::StorageFailure)?;
        removed += 1;
        freed = freed.saturating_add(len);
        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            let meta = dir.join(format!("{name}.meta.json"));
            if meta.exists() {
                let meta_len = file_len_or_zero(&meta);
                let _ = fs::remove_file(&meta);
                freed = freed.saturating_add(meta_len);
            }
        }
    }
    Ok((removed, freed))
}

fn validate_safe_filename(name: &str) -> Result<(), DomainError> {
    if name.is_empty()
        || name.contains("..")
        || name.contains('/')
        || name.contains('\\')
        || name.contains('\0')
    {
        return Err(DomainError::InvalidInput {
            reason: "invalid backup file name",
        });
    }
    Ok(())
}

fn is_unc_or_network(path: &Path) -> bool {
    let s = path.to_string_lossy();
    s.starts_with(r"\\") || s.starts_with("//")
}

fn record_storage_audit(
    db: &Database,
    actor: &str,
    action: &str,
    details: String,
) -> Result<(), DomainError> {
    let now = now_utc_rfc3339()?;
    db.record_audit_event(&AuditEvent {
        id: new_id(),
        action: action.to_string(),
        actor: actor.to_string(),
        target_type: "storage".to_string(),
        target_id: "local_storage".to_string(),
        details_json: serde_json::json!({ "summary": details }).to_string(),
        created_at: now,
    })
}

#[cfg(target_os = "windows")]
fn query_available_disk_bytes(path: &Path) -> Option<u64> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDiskFreeSpaceExW(
            lpDirectoryName: *const u16,
            lpFreeBytesAvailableToCaller: *mut u64,
            lpTotalNumberOfBytes: *mut u64,
            lpTotalNumberOfFreeBytes: *mut u64,
        ) -> i32;
    }

    let wide: Vec<u16> = OsStr::new(path)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut free_available = 0_u64;
    let mut total_bytes = 0_u64;
    let mut total_free = 0_u64;
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free_available,
            &mut total_bytes,
            &mut total_free,
        )
    };
    if ok != 0 { Some(free_available) } else { None }
}

#[cfg(not(target_os = "windows"))]
fn query_available_disk_bytes(_path: &Path) -> Option<u64> {
    None
}
