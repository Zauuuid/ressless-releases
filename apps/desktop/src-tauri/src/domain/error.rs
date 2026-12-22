use thiserror::Error;

/// Domain and persistence errors with safe, non-sensitive display messages.
/// Error strings must never embed raw SQL parameters, collected payloads, or credentials.
#[derive(Debug, Error)]
pub enum DomainError {
    #[error("invalid domain input: {reason}")]
    InvalidInput { reason: &'static str },

    #[error("secret-bearing keys are not permitted in app_settings")]
    SecretNotAllowedInSettings,

    #[error("unsupported database path (network or UNC paths are disallowed for WAL mode)")]
    UnsupportedDatabasePath,

    #[error("requested record was not found")]
    NotFound,

    #[error("unique constraint conflict")]
    Conflict,

    #[error("database integrity or schema validation failed")]
    IntegrityCheckFailed,

    #[error("database operation failed")]
    StorageFailure,

    #[error("backup or restore operation failed")]
    BackupFailure,

    #[error("migration failed")]
    MigrationFailure,
}
