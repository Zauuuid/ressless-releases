use serde::{Deserialize, Serialize};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

use crate::domain::entities::{ObservationState, RelationshipObservation, ScanCompleteness};
use crate::domain::layers::PathVerificationStatus;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum FreshnessState {
    Current,
    Stale,
    Incomplete,
    Unavailable,
}

impl FreshnessState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Current => "current",
            Self::Stale => "stale",
            Self::Incomplete => "incomplete",
            Self::Unavailable => "unavailable",
        }
    }
}

/// Classifies an observation's freshness strictly from its timestamp, source completeness,
/// observation state, and configured freshness window.
///
/// An observation is NEVER demoted solely because it originated in a previous investigation
/// (`run_id` is intentionally ignored here).
pub fn classify_observation_freshness(
    obs: &RelationshipObservation,
    now_rfc3339: &str,
    freshness_window_seconds: i64,
) -> FreshnessState {
    match obs.observation_state {
        ObservationState::Unavailable | ObservationState::NotAuthorized => {
            return FreshnessState::Unavailable;
        }
        ObservationState::Unverified => {
            return FreshnessState::Incomplete;
        }
        ObservationState::ObservedPresent | ObservationState::ObservedAbsentCompleteScan => {}
    }

    if obs.scan_completeness != ScanCompleteness::Complete {
        return FreshnessState::Incomplete;
    }

    let Ok(now) = OffsetDateTime::parse(now_rfc3339, &Rfc3339) else {
        return FreshnessState::Incomplete;
    };
    let Ok(observed) = OffsetDateTime::parse(&obs.observed_at, &Rfc3339) else {
        return FreshnessState::Incomplete;
    };

    let age_seconds = (now - observed).whole_seconds();
    if age_seconds <= freshness_window_seconds {
        FreshnessState::Current
    } else {
        FreshnessState::Stale
    }
}

/// Composes path-level verification status strictly from the freshness of each edge in the path.
pub fn compose_path_verification(edge_freshness: &[FreshnessState]) -> PathVerificationStatus {
    if edge_freshness.is_empty() {
        return PathVerificationStatus::PartialEvidence;
    }
    if edge_freshness
        .iter()
        .any(|f| matches!(f, FreshnessState::Incomplete | FreshnessState::Unavailable))
    {
        return PathVerificationStatus::PartialEvidence;
    }
    if edge_freshness
        .iter()
        .any(|f| matches!(f, FreshnessState::Stale))
    {
        return PathVerificationStatus::StaleEvidence;
    }
    PathVerificationStatus::VerifiedCurrent
}
