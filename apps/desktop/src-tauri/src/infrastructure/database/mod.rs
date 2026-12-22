pub mod layers_repository;
pub mod migrations;
pub mod monitor_repository;
pub mod provider_cache_repository;
pub mod repositories;

pub use monitor_repository::{AccountMonitorDto, MonitorCheckResultDto, MonitorDiffDto, compute_snapshot_diff};
pub use provider_cache_repository::{ProviderRequestLogDto, ProviderUsageSummaryDto};

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use rusqlite::backup::Backup;
use rusqlite::{Connection, OpenFlags};

use crate::domain::DomainError;
use migrations::run_migrations;

/// Managed local SQLite database with single-writer serialization, WAL mode,
/// schema migrations, and SQLite backup/restore API support.
pub struct Database {
    conn: Mutex<Connection>,
    path: Option<PathBuf>,
}

impl Database {
    /// Opens (or creates) a local SQLite database at `path`, enables WAL mode
    /// and foreign keys, and runs pending schema migrations.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, DomainError> {
        let path_ref = path.as_ref();
        if is_network_or_unc_path(path_ref) {
            return Err(DomainError::UnsupportedDatabasePath);
        }

        if let Some(parent) = path_ref.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|_| DomainError::StorageFailure)?;
        }

        let mut conn = Connection::open(path_ref).map_err(|_| DomainError::StorageFailure)?;
        conn.pragma_update(None, "foreign_keys", "ON")
            .map_err(|_| DomainError::StorageFailure)?;
        conn.pragma_update(None, "busy_timeout", 5000_i64)
            .map_err(|_| DomainError::StorageFailure)?;
        conn.pragma_update(None, "journal_mode", "WAL")
            .map_err(|_| DomainError::StorageFailure)?;
        conn.pragma_update(None, "synchronous", "NORMAL")
            .map_err(|_| DomainError::StorageFailure)?;

        run_migrations(&mut conn)?;

        Ok(Self {
            conn: Mutex::new(conn),
            path: Some(path_ref.to_path_buf()),
        })
    }

    /// Opens an in-memory SQLite database with foreign keys and migrations applied.
    pub fn open_in_memory() -> Result<Self, DomainError> {
        let mut conn = Connection::open_in_memory().map_err(|_| DomainError::StorageFailure)?;
        conn.pragma_update(None, "foreign_keys", "ON")
            .map_err(|_| DomainError::StorageFailure)?;
        run_migrations(&mut conn)?;

        Ok(Self {
            conn: Mutex::new(conn),
            path: None,
        })
    }

    /// Returns the filesystem path if backed by a file.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub(crate) fn lock_conn(&self) -> Result<MutexGuard<'_, Connection>, DomainError> {
        self.conn.lock().map_err(|_| DomainError::StorageFailure)
    }

    /// Returns the bundled SQLite engine version string.
    pub fn sqlite_version(&self) -> Result<String, DomainError> {
        let conn = self.lock_conn()?;
        conn.query_row("SELECT sqlite_version()", [], |row| row.get(0))
            .map_err(|_| DomainError::StorageFailure)
    }

    /// Returns the current SQLite schema version (`PRAGMA user_version`), independent of app version.
    pub fn schema_version(&self) -> Result<i64, DomainError> {
        let conn = self.lock_conn()?;
        conn.pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(|_| DomainError::StorageFailure)
    }

    /// Returns the active SQLite journal mode (e.g., `"wal"` or `"memory"`).
    pub fn journal_mode(&self) -> Result<String, DomainError> {
        let conn = self.lock_conn()?;
        conn.pragma_query_value(None, "journal_mode", |row| row.get(0))
            .map_err(|_| DomainError::StorageFailure)
    }

    /// Executes an explicit WAL truncate checkpoint followed by `VACUUM` and `integrity_check`.
    pub fn wal_checkpoint_and_vacuum(&self) -> Result<(), DomainError> {
        let conn = self.lock_conn()?;
        conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE); VACUUM;")
            .map_err(|_| DomainError::StorageFailure)?;
        verify_conn_integrity(&conn)
    }

    /// Counts rows across primary canonical, history, and audit tables.
    pub fn table_row_counts(&self) -> Result<DatabaseRowCounts, DomainError> {
        let conn = self.lock_conn()?;
        let count_table = |table: &str| -> Result<usize, DomainError> {
            let sql = format!("SELECT COUNT(*) FROM {table}");
            let count: i64 = conn
                .query_row(&sql, [], |row| row.get(0))
                .map_err(|_| DomainError::StorageFailure)?;
            Ok(usize::try_from(count).unwrap_or(0))
        };

        Ok(DatabaseRowCounts {
            investigations: count_table("investigations")?,
            subjects: count_table("subjects")?,
            accounts: count_table("accounts")?,
            relationships: count_table("relationships")?,
            snapshots: count_table("snapshots")?,
            evidence_items: count_table("evidence_items")?,
            audit_events: count_table("audit_events")?,
        })
    }

    /// Runs `PRAGMA integrity_check` and verifies it returns `"ok"`.
    pub fn verify_integrity(&self) -> Result<(), DomainError> {
        let conn = self.lock_conn()?;
        verify_conn_integrity(&conn)
    }

    /// Creates a consistent online backup using SQLite's backup API (safe with WAL).
    pub fn backup_to(&self, dest_path: impl AsRef<Path>) -> Result<(), DomainError> {
        let dest = dest_path.as_ref();
        if is_network_or_unc_path(dest) {
            return Err(DomainError::UnsupportedDatabasePath);
        }

        if let Some(parent) = dest.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|_| DomainError::BackupFailure)?;
        }

        let src = self.lock_conn()?;
        let mut dst = Connection::open(dest).map_err(|_| DomainError::BackupFailure)?;
        let backup = Backup::new(&src, &mut dst).map_err(|_| DomainError::BackupFailure)?;
        backup
            .run_to_completion(100, Duration::from_millis(10), None)
            .map_err(|_| DomainError::BackupFailure)?;

        Ok(())
    }

    /// Validates a backup file and restores it into the active database connection.
    /// Rejects missing, corrupt, or uninitialized files without altering the live database.
    pub fn restore_from(&self, backup_path: impl AsRef<Path>) -> Result<(), DomainError> {
        let src_path = backup_path.as_ref();
        if !src_path.exists() {
            return Err(DomainError::BackupFailure);
        }

        let backup_conn = Connection::open_with_flags(
            src_path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(|_| DomainError::BackupFailure)?;

        verify_conn_integrity(&backup_conn).map_err(|_| DomainError::IntegrityCheckFailed)?;

        let user_version: i64 = backup_conn
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(|_| DomainError::IntegrityCheckFailed)?;
        if user_version < 1 {
            return Err(DomainError::IntegrityCheckFailed);
        }

        let mut live_conn = self.lock_conn()?;
        {
            let backup =
                Backup::new(&backup_conn, &mut live_conn).map_err(|_| DomainError::BackupFailure)?;
            backup
                .run_to_completion(100, Duration::from_millis(10), None)
                .map_err(|_| DomainError::BackupFailure)?;
        }

        live_conn
            .pragma_update(None, "foreign_keys", "ON")
            .map_err(|_| DomainError::StorageFailure)?;
        run_migrations(&mut live_conn)?;

        Ok(())
    }
}

fn verify_conn_integrity(conn: &Connection) -> Result<(), DomainError> {
    let result: String = conn
        .pragma_query_value(None, "integrity_check", |row| row.get(0))
        .map_err(|_| DomainError::IntegrityCheckFailed)?;
    if result.eq_ignore_ascii_case("ok") {
        Ok(())
    } else {
        Err(DomainError::IntegrityCheckFailed)
    }
}

fn is_network_or_unc_path(path: &Path) -> bool {
    let s = path.to_string_lossy();
    s.starts_with(r"\\") || s.starts_with("//")
}

/// Row counts for canonical, historical, and audit tables.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DatabaseRowCounts {
    pub investigations: usize,
    pub subjects: usize,
    pub accounts: usize,
    pub relationships: usize,
    pub snapshots: usize,
    pub evidence_items: usize,
    pub audit_events: usize,
}
