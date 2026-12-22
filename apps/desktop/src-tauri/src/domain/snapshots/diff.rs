use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::domain::{
    AccountObservation, ObservationState, RelationshipObservation, ScanCompleteness,
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FieldChangeKind {
    Added,
    Changed,
    Unchanged,
    RemovedAfterCompleteCheck,
    Unavailable,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FieldDiff {
    pub field_name: String,
    pub change_kind: FieldChangeKind,
    pub previous_value_json: Option<String>,
    pub current_value_json: Option<String>,
    pub previous_observed_at: Option<String>,
    pub current_observed_at: String,
    pub source: String,
    pub authorization_scope: String,
    pub scan_completeness: ScanCompleteness,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RelationshipDiff {
    pub relationship_id: String,
    pub change_kind: FieldChangeKind,
    pub previous_state: Option<ObservationState>,
    pub current_state: ObservationState,
    pub previous_observed_at: Option<String>,
    pub current_observed_at: String,
    pub source: String,
    pub authorization_scope: String,
    pub scan_completeness: ScanCompleteness,
}

/// Computes deterministic per-field diffs while preserving prior observed values.
/// Incomplete refreshes never erase historical facts or fabricate deletions.
pub fn compute_account_field_diffs(observations: &[AccountObservation]) -> Vec<FieldDiff> {
    let mut by_field: BTreeMap<&str, Vec<&AccountObservation>> = BTreeMap::new();
    for obs in observations {
        by_field.entry(obs.field_name.as_str()).or_default().push(obs);
    }

    let mut diffs = Vec::with_capacity(by_field.len());
    for (field_name, mut history) in by_field {
        history.sort_by(|a, b| {
            a.observed_at
                .cmp(&b.observed_at)
                .then_with(|| a.created_at.cmp(&b.created_at))
                .then_with(|| a.id.cmp(&b.id))
        });

        let latest = history[history.len() - 1];
        let prior_present = history[..history.len() - 1]
            .iter()
            .rev()
            .find(|o| o.observation_state == ObservationState::ObservedPresent)
            .copied();

        let previous_value_json = prior_present.and_then(|o| o.field_value_json.clone());
        let previous_observed_at = prior_present.map(|o| o.observed_at.clone());

        let (change_kind, current_value_json) = match latest.observation_state {
            ObservationState::ObservedPresent => {
                let kind = match &previous_value_json {
                    None => FieldChangeKind::Added,
                    Some(prev) if Some(prev) == latest.field_value_json.as_ref() => {
                        FieldChangeKind::Unchanged
                    }
                    Some(_) => FieldChangeKind::Changed,
                };
                (kind, latest.field_value_json.clone())
            }
            ObservationState::ObservedAbsentCompleteScan => {
                if latest.scan_completeness == ScanCompleteness::Complete {
                    (FieldChangeKind::RemovedAfterCompleteCheck, None)
                } else {
                    (FieldChangeKind::Unknown, None)
                }
            }
            ObservationState::Unavailable | ObservationState::NotAuthorized => {
                (FieldChangeKind::Unavailable, None)
            }
            ObservationState::Unverified => (FieldChangeKind::Unknown, None),
        };

        diffs.push(FieldDiff {
            field_name: field_name.to_string(),
            change_kind,
            previous_value_json,
            current_value_json,
            previous_observed_at,
            current_observed_at: latest.observed_at.clone(),
            source: latest.source.clone(),
            authorization_scope: latest.authorization_scope.clone(),
            scan_completeness: latest.scan_completeness,
        });
    }

    diffs
}

/// Computes deterministic relationship state diff from chronological observations.
pub fn compute_relationship_diff(
    relationship_id: &str,
    observations: &[RelationshipObservation],
) -> Option<RelationshipDiff> {
    if observations.is_empty() {
        return None;
    }

    let mut history: Vec<&RelationshipObservation> = observations.iter().collect();
    history.sort_by(|a, b| {
        a.observed_at
            .cmp(&b.observed_at)
            .then_with(|| a.created_at.cmp(&b.created_at))
            .then_with(|| a.id.cmp(&b.id))
    });

    let latest = history[history.len() - 1];
    let prior = if history.len() >= 2 {
        Some(history[history.len() - 2])
    } else {
        None
    };

    let change_kind = match latest.observation_state {
        ObservationState::ObservedPresent => match prior.map(|p| p.observation_state) {
            None => FieldChangeKind::Added,
            Some(ObservationState::ObservedPresent) => FieldChangeKind::Unchanged,
            Some(_) => FieldChangeKind::Changed,
        },
        ObservationState::ObservedAbsentCompleteScan => {
            if latest.scan_completeness == ScanCompleteness::Complete {
                FieldChangeKind::RemovedAfterCompleteCheck
            } else {
                FieldChangeKind::Unknown
            }
        }
        ObservationState::Unavailable | ObservationState::NotAuthorized => {
            FieldChangeKind::Unavailable
        }
        ObservationState::Unverified => FieldChangeKind::Unknown,
    };

    Some(RelationshipDiff {
        relationship_id: relationship_id.to_string(),
        change_kind,
        previous_state: prior.map(|p| p.observation_state),
        current_state: latest.observation_state,
        previous_observed_at: prior.map(|p| p.observed_at.clone()),
        current_observed_at: latest.observed_at.clone(),
        source: latest.source.clone(),
        authorization_scope: latest.authorization_scope.clone(),
        scan_completeness: latest.scan_completeness,
    })
}
