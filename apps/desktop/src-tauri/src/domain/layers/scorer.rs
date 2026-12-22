use serde::{Deserialize, Serialize};

use crate::domain::layers::{ExpansionStatus, InvestigationSide};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoringInput {
    pub account_id: String,
    pub side: InvestigationSide,
    pub min_depth: i64,
    pub expansion_status: ExpansionStatus,
    pub present_on_opposite_side: bool,
    pub provenance_count: usize,
    pub local_link_count: usize,
    pub has_mutual_relationship: bool,
    pub has_incomplete_or_stale_evidence: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScoredCandidate {
    pub account_id: String,
    pub side: InvestigationSide,
    pub analytical_score: i64,
    pub reasons: Vec<String>,
    pub user_priority: i64,
}

/// Computes an explainable analytical priority score for a frontier candidate.
/// `user_priority` is stored separately and NEVER alters `analytical_score`.
pub fn score_candidate(input: &ScoringInput, user_priority: i64) -> ScoredCandidate {
    let mut score: i64 = 0;
    let mut reasons = Vec::new();

    if input.min_depth == 0 {
        score += 30;
        reasons.push("unexpanded_root:+30".to_string());
    }

    if input.present_on_opposite_side {
        score += 50;
        reasons.push("present_on_opposite_side:+50".to_string());
    }

    if input.provenance_count > 1 {
        let extra = ((input.provenance_count - 1) as i64 * 12).min(36);
        score += extra;
        reasons.push(format!("multi_path:+{extra}"));
    }

    if input.local_link_count > 0 {
        let conn = (input.local_link_count.min(3) as i64) * 8;
        score += conn;
        reasons.push(format!("local_connectivity:+{conn}"));
    }

    if input.has_mutual_relationship {
        score += 15;
        reasons.push("mutual_relationship:+15".to_string());
    }

    if matches!(
        input.expansion_status,
        ExpansionStatus::Discovered | ExpansionStatus::PartiallyExpanded
    ) {
        score += 10;
        reasons.push("expandable:+10".to_string());
    }

    if input.min_depth > 0 {
        let penalty = input.min_depth * 4;
        score -= penalty;
        reasons.push(format!("depth_penalty:-{penalty}"));
    }

    if input.has_incomplete_or_stale_evidence {
        score -= 10;
        reasons.push("incomplete_or_stale:-10".to_string());
    }

    ScoredCandidate {
        account_id: input.account_id.clone(),
        side: input.side,
        analytical_score: score,
        reasons,
        user_priority,
    }
}

/// Sorts candidates either strictly by `analytical_score` (default analytical ranking)
/// or with `user_priority` applied first when explicitly requested by the investigator.
pub fn sort_candidates(candidates: &mut [ScoredCandidate], respect_user_priority: bool) {
    candidates.sort_by(|a, b| {
        if respect_user_priority {
            b.user_priority
                .cmp(&a.user_priority)
                .then_with(|| b.analytical_score.cmp(&a.analytical_score))
                .then_with(|| a.account_id.cmp(&b.account_id))
        } else {
            b.analytical_score
                .cmp(&a.analytical_score)
                .then_with(|| a.account_id.cmp(&b.account_id))
        }
    });
}
