use rusqlite::Connection;
use rusqlite_migration::{M, Migrations};

use super::Database;
use crate::domain::DomainError;
use crate::infrastructure::storage_manager::{BackupRecord, StorageLayout, create_verified_backup};

const INITIAL_SCHEMA_SQL: &str = include_str!("../../../migrations/0001_initial_schema.sql");
const LAYERS_SCHEMA_SQL: &str = include_str!("../../../migrations/0002_layers_engine.sql");
const LAYERS_SCHEMA_DOWN_SQL: &str = include_str!("../../../migrations/0002_layers_engine_down.sql");
const PROVIDER_CACHE_SCHEMA_SQL: &str =
    include_str!("../../../migrations/0003_provider_cache_and_usage.sql");
const PROVIDER_CACHE_SCHEMA_DOWN_SQL: &str =
    include_str!("../../../migrations/0003_provider_cache_and_usage_down.sql");
const ACCOUNT_MONITORS_SCHEMA_SQL: &str =
    include_str!("../../../migrations/0004_account_monitors.sql");
const ACCOUNT_MONITORS_SCHEMA_DOWN_SQL: &str =
    include_str!("../../../migrations/0004_account_monitors_down.sql");

/// Returns the ordered list of SQLite schema migrations.
pub fn migrations() -> Migrations<'static> {
    Migrations::new(vec![
        M::up(INITIAL_SCHEMA_SQL),
        M::up(LAYERS_SCHEMA_SQL).down(LAYERS_SCHEMA_DOWN_SQL),
        M::up(PROVIDER_CACHE_SCHEMA_SQL).down(PROVIDER_CACHE_SCHEMA_DOWN_SQL),
        M::up(ACCOUNT_MONITORS_SCHEMA_SQL).down(ACCOUNT_MONITORS_SCHEMA_DOWN_SQL),
    ])
}

/// Applies all pending schema migrations to an open SQLite connection.
pub fn run_migrations(conn: &mut Connection) -> Result<(), DomainError> {
    migrations()
        .to_latest(conn)
        .map_err(|_| DomainError::MigrationFailure)
}

/// Safely rolls back the database schema to `target_version` after creating a
/// SHA-256 verified backup so user data is never lost silently.
pub fn rollback_to_version_safe(
    db: &Database,
    layout: &StorageLayout,
    target_version: usize,
    actor: &str,
) -> Result<BackupRecord, DomainError> {
    let backup = create_verified_backup(db, layout, actor)?;
    let mut conn = db.lock_conn()?;
    migrations()
        .to_version(&mut conn, target_version)
        .map_err(|_| DomainError::MigrationFailure)?;
    Ok(backup)
}
