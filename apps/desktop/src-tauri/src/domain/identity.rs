use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use uuid::Uuid;

use super::entities::RelationshipDirection;
use super::error::DomainError;

/// Generates a time-ordered UUID v7 string for local entities.
pub fn new_id() -> String {
    Uuid::now_v7().to_string()
}

/// Returns the current UTC timestamp formatted as RFC 3339.
pub fn now_utc_rfc3339() -> Result<String, DomainError> {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .map_err(|_| DomainError::InvalidInput {
            reason: "failed to format current UTC timestamp",
        })
}

/// Builds a deterministic canonical account key from platform and stable platform ID or handle.
pub fn canonical_account_key(
    platform: &str,
    platform_account_id: Option<&str>,
    handle: Option<&str>,
) -> Result<String, DomainError> {
    let norm_platform = platform.trim().to_ascii_lowercase();
    if norm_platform.is_empty() {
        return Err(DomainError::InvalidInput {
            reason: "platform must not be empty",
        });
    }

    if let Some(pid) = platform_account_id.map(str::trim).filter(|s| !s.is_empty()) {
        return Ok(format!("{norm_platform}:id:{pid}"));
    }

    if let Some(raw_handle) = handle {
        let norm_handle = raw_handle.trim().trim_start_matches('@').to_ascii_lowercase();
        if !norm_handle.is_empty() {
            return Ok(format!("{norm_platform}:handle:{norm_handle}"));
        }
    }

    Err(DomainError::InvalidInput {
        reason: "either platform_account_id or handle is required",
    })
}

/// Builds a deterministic canonical relationship key.
/// Directed: `"{src}->{dst}:{rel_type}"`.
/// Undirected: sorts endpoints lexicographically `"{a}<->{b}:{rel_type}"`.
pub fn canonical_relationship_key(
    source_account_id: &str,
    target_account_id: &str,
    relationship_type: &str,
    direction: RelationshipDirection,
) -> Result<String, DomainError> {
    let src = source_account_id.trim();
    let dst = target_account_id.trim();
    let rel = relationship_type.trim().to_ascii_lowercase();

    if src.is_empty() || dst.is_empty() || rel.is_empty() {
        return Err(DomainError::InvalidInput {
            reason: "relationship endpoints and type must not be empty",
        });
    }

    match direction {
        RelationshipDirection::Directed => Ok(format!("{src}->{dst}:{rel}")),
        RelationshipDirection::Undirected => {
            if src <= dst {
                Ok(format!("{src}<->{dst}:{rel}"))
            } else {
                Ok(format!("{dst}<->{src}:{rel}"))
            }
        }
    }
}

/// Rejects setting keys that appear to store credentials, tokens, or secrets.
pub fn validate_setting_key(key: &str) -> Result<(), DomainError> {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return Err(DomainError::InvalidInput {
            reason: "setting key must not be empty",
        });
    }

    let lower = trimmed.to_ascii_lowercase();
    const FORBIDDEN_SUBSTRINGS: [&str; 7] = [
        "token",
        "secret",
        "password",
        "cookie",
        "credential",
        "api_key",
        "private_key",
    ];

    if FORBIDDEN_SUBSTRINGS
        .iter()
        .any(|pattern| lower.contains(pattern))
    {
        return Err(DomainError::SecretNotAllowedInSettings);
    }

    Ok(())
}
