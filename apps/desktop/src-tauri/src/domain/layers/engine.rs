use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::domain::discovery::{Clock, DiscoveryControl, DiscoverySource, NeighborPageResult};
use crate::domain::entities::{
    Account, ObservationState, Relationship, RelationshipDirection, RelationshipObservation,
};
use crate::domain::error::DomainError;
use crate::domain::layers::{
    classify_observation_freshness, compute_independent_path_groups, compute_path_hash,
    deterministic_provenance_key, find_directed_paths, find_proximity_paths, score_candidate,
    sort_candidates, AccountSideState, ConnectionPath, DiscoveryProvenance, ExpansionStatus,
    FreshnessState, GraphEdge, InvestigationBudget, InvestigationIdentity, InvestigationSide,
    PathKind, ScoredCandidate, ScoringInput,
};
use crate::domain::repositories::{
    AccountRepository, ObservationRepository, RelationshipRepository,
};
use crate::domain::{canonical_account_key, canonical_relationship_key, new_id};
use crate::infrastructure::database::Database;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LayersStopReason {
    DesiredPathsReached,
    FirstPathFound,
    BudgetAccountsExhausted,
    BudgetExpansionsExhausted,
    BudgetRequestsExhausted,
    RateLimited,
    NotAuthorized,
    DepthLimitReached,
    NoExpandableCandidates,
    Paused,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExpansionOutcome {
    pub account_id: String,
    pub side: InvestigationSide,
    pub status: ExpansionStatus,
    pub neighbors_discovered: usize,
    pub requests_used: i64,
    pub new_directed_paths: usize,
    pub new_proximity_paths: usize,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SessionOutcome {
    pub expansions_performed: i64,
    pub requests_used: i64,
    pub directed_paths_found: usize,
    pub proximity_paths_found: usize,
    pub stop_reason: LayersStopReason,
}

pub struct BidirectionalLayersEngine<'a> {
    pub db: &'a Database,
    pub clock: &'a dyn Clock,
    pub freshness_window_seconds: i64,
}

impl<'a> BidirectionalLayersEngine<'a> {
    pub fn new(db: &'a Database, clock: &'a dyn Clock, freshness_window_seconds: i64) -> Self {
        Self {
            db,
            clock,
            freshness_window_seconds,
        }
    }

    pub fn initialize_investigation(
        &self,
        investigation_id: &str,
        target_account_id: &str,
        investigator_account_id: &str,
        budget: &InvestigationBudget,
    ) -> Result<(), DomainError> {
        self.initialize_investigation_optional(
            investigation_id,
            target_account_id,
            Some(investigator_account_id),
            budget,
        )
    }

    pub fn initialize_investigation_optional(
        &self,
        investigation_id: &str,
        target_account_id: &str,
        investigator_account_id: Option<&str>,
        budget: &InvestigationBudget,
    ) -> Result<(), DomainError> {
        let now = self.clock.now_rfc3339()?;
        self.db.upsert_investigation_budget(budget)?;

        let mut identities = vec![(InvestigationSide::Target, target_account_id)];
        if let Some(inv_id) = investigator_account_id.map(str::trim).filter(|s| !s.is_empty()) {
            identities.push((InvestigationSide::Investigator, inv_id));
        }

        for (role, acc_id) in identities {
            self.db.upsert_investigation_identity(&InvestigationIdentity {
                id: new_id(),
                investigation_id: investigation_id.to_string(),
                role,
                account_id: acc_id.to_string(),
                created_at: now.clone(),
            })?;

            let prov_key =
                deterministic_provenance_key(acc_id, role, None, None, 0, "investigation_root");
            self.db.record_discovery_provenance(&DiscoveryProvenance {
                id: new_id(),
                investigation_id: investigation_id.to_string(),
                provenance_key: prov_key,
                account_id: acc_id.to_string(),
                side: role,
                parent_account_id: None,
                relationship_id: None,
                layer_depth: 0,
                source: "investigation_root".to_string(),
                observed_at: now.clone(),
                created_at: now.clone(),
            })?;

            if self
                .db
                .get_account_side_state(investigation_id, acc_id, role)?
                .is_some()
            {
                continue;
            }
            self.db.upsert_account_side_state(&AccountSideState {
                id: new_id(),
                investigation_id: investigation_id.to_string(),
                account_id: acc_id.to_string(),
                side: role,
                min_depth: 0,
                expansion_status: ExpansionStatus::Discovered,
                analytical_score: 100,
                analytical_reasons: vec!["investigation_root".to_string()],
                last_error_code: None,
                discovered_at: now.clone(),
                expanded_at: None,
                updated_at: now.clone(),
            })?;
        }
        Ok(())
    }

    pub fn recommend_next_candidates(
        &self,
        investigation_id: &str,
        side: InvestigationSide,
        limit: usize,
    ) -> Result<Vec<ScoredCandidate>, DomainError> {
        let now = self.clock.now_rfc3339()?;
        let budget = self
            .db
            .get_investigation_budget(investigation_id)?
            .unwrap_or_else(|| InvestigationBudget::default_for(investigation_id, now.clone()));
        let max_depth = match side {
            InvestigationSide::Target => budget.max_target_depth,
            InvestigationSide::Investigator => budget.max_investigator_depth,
        };

        let all_sides = self.db.list_account_side_states(investigation_id, None)?;
        let opposite_accounts: HashSet<String> = all_sides
            .iter()
            .filter(|s| s.side == side.opposite())
            .map(|s| s.account_id.clone())
            .collect();

        let side_states: Vec<AccountSideState> = all_sides
            .into_iter()
            .filter(|s| {
                s.side == side && s.expansion_status.is_expandable() && s.min_depth < max_depth
            })
            .collect();

        let account_ids: Vec<String> = side_states.iter().map(|s| s.account_id.clone()).collect();
        let rels = self.db.list_relationships_involving_accounts(&account_ids)?;

        let mut scored = Vec::new();
        for state in side_states {
            let ann = self
                .db
                .get_account_annotation(investigation_id, &state.account_id)?;
            if ann.as_ref().is_some_and(|a| a.is_excluded) {
                continue;
            }
            let user_priority = ann.map_or(0, |a| a.user_priority);

            let provenance_count =
                self.db
                    .count_provenance_for_account_side(investigation_id, &state.account_id, side)?;

            let mut outgoing = HashSet::new();
            let mut incoming = HashSet::new();
            let mut local_links = 0usize;
            let mut has_stale_or_incomplete = false;

            for r in &rels {
                if r.source_account_id == state.account_id {
                    local_links += 1;
                    outgoing.insert(r.target_account_id.as_str());
                } else if r.target_account_id == state.account_id {
                    local_links += 1;
                    incoming.insert(r.source_account_id.as_str());
                } else {
                    continue;
                }
                let obs = self.db.list_relationship_observations(&r.id)?;
                if let Some(latest) = obs.iter().max_by(|a, b| a.observed_at.cmp(&b.observed_at)) {
                    let f =
                        classify_observation_freshness(latest, &now, self.freshness_window_seconds);
                    if !matches!(f, FreshnessState::Current) {
                        has_stale_or_incomplete = true;
                    }
                }
            }

            let has_mutual = outgoing.iter().any(|id| incoming.contains(id));

            let candidate = score_candidate(
                &ScoringInput {
                    account_id: state.account_id.clone(),
                    side,
                    min_depth: state.min_depth,
                    expansion_status: state.expansion_status,
                    present_on_opposite_side: opposite_accounts.contains(&state.account_id),
                    provenance_count,
                    local_link_count: local_links,
                    has_mutual_relationship: has_mutual,
                    has_incomplete_or_stale_evidence: has_stale_or_incomplete,
                },
                user_priority,
            );

            let mut updated_state = state;
            updated_state.analytical_score = candidate.analytical_score;
            updated_state.analytical_reasons = candidate.reasons.clone();
            updated_state.updated_at = now.clone();
            self.db.upsert_account_side_state(&updated_state)?;

            scored.push(candidate);
        }

        sort_candidates(&mut scored, false);
        scored.truncate(limit);
        Ok(scored)
    }

    pub fn expand_account(
        &self,
        investigation_id: &str,
        account_id: &str,
        side: InvestigationSide,
        source: &dyn DiscoverySource,
        control: &DiscoveryControl,
    ) -> Result<ExpansionOutcome, DomainError> {
        if control.is_cancelled() {
            return Err(DomainError::InvalidInput {
                reason: "investigation control is cancelled",
            });
        }
        if control.is_paused() {
            return Err(DomainError::InvalidInput {
                reason: "investigation control is paused",
            });
        }

        let account = self.db.get_account(account_id)?.ok_or(DomainError::NotFound)?;

        let mut side_state = self
            .db
            .get_account_side_state(investigation_id, account_id, side)?
            .ok_or(DomainError::NotFound)?;

        let now = self.clock.now_rfc3339()?;
        let budget = self
            .db
            .get_investigation_budget(investigation_id)?
            .unwrap_or_else(|| InvestigationBudget::default_for(investigation_id, now.clone()));

        side_state.expansion_status = ExpansionStatus::Analyzing;
        side_state.updated_at = now.clone();
        self.db.upsert_account_side_state(&side_state)?;

        let mut cursor: Option<String> = None;
        let mut requests_used = 0i64;
        let mut neighbors_discovered = 0usize;
        let mut final_status = ExpansionStatus::Expanded;
        let mut last_error: Option<String> = None;

        loop {
            if control.is_cancelled() {
                final_status = ExpansionStatus::PartiallyExpanded;
                last_error = Some("cancelled".to_string());
                break;
            }
            if requests_used >= budget.max_requests {
                final_status = ExpansionStatus::PartiallyExpanded;
                last_error = Some("max_requests_reached".to_string());
                break;
            }

            requests_used += 1;
            let requested_fields = vec!["relationships".to_string()];
            match source.fetch_neighbors(&account, &requested_fields, cursor.as_deref()) {
                NeighborPageResult::Page(page) => {
                    let current_accounts = self
                        .db
                        .count_distinct_investigation_accounts(investigation_id)?;
                    let mut budget_hit = false;

                    for neighbor in page.neighbors {
                        let c_key = canonical_account_key(
                            &neighbor.platform,
                            neighbor.platform_account_id.as_deref(),
                            neighbor.primary_handle.as_deref(),
                        )?;
                        let existing = self.db.find_account(
                            &c_key,
                            &neighbor.platform,
                            neighbor.platform_account_id.as_deref(),
                            neighbor.primary_handle.as_deref(),
                        )?;
                        let c_key = existing.as_ref().map_or(c_key, |a| a.canonical_key.clone());
                        if existing.is_none()
                            && current_accounts + (neighbors_discovered as i64) >= budget.max_accounts
                        {
                            budget_hit = true;
                            break;
                        }

                        let neighbor_acc = self.db.upsert_account(&Account {
                            id: existing.map_or_else(new_id, |a| a.id),
                            platform: neighbor.platform.clone(),
                            platform_account_id: neighbor.platform_account_id.clone(),
                            canonical_key: c_key,
                            primary_handle: neighbor.primary_handle.clone(),
                            display_name: neighbor.display_name.clone(),
                            created_at: now.clone(),
                            updated_at: now.clone(),
                        })?;

                        // Preserve true directional semantics!
                        let (src_id, dst_id, rel_type) =
                            if neighbor.relationship_type.eq_ignore_ascii_case("followed_by") {
                                (
                                    neighbor_acc.id.clone(),
                                    account.id.clone(),
                                    "follows".to_string(),
                                )
                            } else {
                                (
                                    account.id.clone(),
                                    neighbor_acc.id.clone(),
                                    neighbor.relationship_type.clone(),
                                )
                            };

                        let rel_key = canonical_relationship_key(
                            &src_id,
                            &dst_id,
                            &rel_type,
                            RelationshipDirection::Directed,
                        )?;
                        let existing_rel = self.db.get_relationship_by_canonical_key(&rel_key)?;
                        let rel_id = existing_rel
                            .as_ref()
                            .map_or_else(new_id, |r| r.id.clone());

                        self.db.upsert_relationship(&Relationship {
                            id: rel_id.clone(),
                            source_account_id: src_id,
                            target_account_id: dst_id,
                            relationship_type: rel_type,
                            direction: RelationshipDirection::Directed,
                            canonical_key: rel_key,
                            first_seen_at: existing_rel
                                .as_ref()
                                .map_or_else(|| now.clone(), |r| r.first_seen_at.clone()),
                            last_seen_at: Some(now.clone()),
                            last_checked_at: Some(now.clone()),
                            created_at: existing_rel
                                .as_ref()
                                .map_or_else(|| now.clone(), |r| r.created_at.clone()),
                        })?;

                        self.db.record_relationship_observation(&RelationshipObservation {
                            id: new_id(),
                            relationship_id: rel_id.clone(),
                            run_id: None,
                            source: source.source_id().to_string(),
                            authorization_scope: page.authorization_scope.clone(),
                            observation_state: ObservationState::ObservedPresent,
                            scan_completeness: page.completeness,
                            observed_at: now.clone(),
                            created_at: now.clone(),
                        })?;

                        let next_depth = side_state.min_depth + 1;
                        let prov_key = deterministic_provenance_key(
                            &neighbor_acc.id,
                            side,
                            Some(&account.id),
                            Some(&rel_id),
                            next_depth,
                            source.source_id(),
                        );
                        self.db.record_discovery_provenance(&DiscoveryProvenance {
                            id: new_id(),
                            investigation_id: investigation_id.to_string(),
                            provenance_key: prov_key,
                            account_id: neighbor_acc.id.clone(),
                            side,
                            parent_account_id: Some(account.id.clone()),
                            relationship_id: Some(rel_id),
                            layer_depth: next_depth,
                            source: source.source_id().to_string(),
                            observed_at: now.clone(),
                            created_at: now.clone(),
                        })?;

                        let existing_side = self.db.get_account_side_state(
                            investigation_id,
                            &neighbor_acc.id,
                            side,
                        )?;
                        if existing_side.is_none() {
                            self.db.upsert_account_side_state(&AccountSideState {
                                id: new_id(),
                                investigation_id: investigation_id.to_string(),
                                account_id: neighbor_acc.id.clone(),
                                side,
                                min_depth: next_depth,
                                expansion_status: ExpansionStatus::Discovered,
                                analytical_score: 0,
                                analytical_reasons: Vec::new(),
                                last_error_code: None,
                                discovered_at: now.clone(),
                                expanded_at: None,
                                updated_at: now.clone(),
                            })?;
                        } else if let Some(mut ex) = existing_side
                            && next_depth < ex.min_depth
                        {
                            ex.min_depth = next_depth;
                            ex.updated_at = now.clone();
                            self.db.upsert_account_side_state(&ex)?;
                        }

                        neighbors_discovered += 1;
                    }

                    if budget_hit {
                        final_status = ExpansionStatus::PartiallyExpanded;
                        last_error = Some("max_accounts_reached".to_string());
                        break;
                    }

                    if let Some(next_c) = page.next_cursor {
                        cursor = Some(next_c);
                    } else {
                        break;
                    }
                }
                NeighborPageResult::NotAuthorized { reason, .. } => {
                    final_status = ExpansionStatus::Restricted;
                    last_error = Some(reason.to_string());
                    break;
                }
                NeighborPageResult::Unavailable { reason } => {
                    final_status = if neighbors_discovered > 0 {
                        ExpansionStatus::PartiallyExpanded
                    } else {
                        ExpansionStatus::Failed
                    };
                    last_error = Some(reason.to_string());
                    break;
                }
                NeighborPageResult::TransientFailure { error_code } => {
                    final_status = if neighbors_discovered > 0 {
                        ExpansionStatus::PartiallyExpanded
                    } else {
                        ExpansionStatus::Failed
                    };
                    last_error = Some(error_code.to_string());
                    break;
                }
            }
        }

        let end_now = self.clock.now_rfc3339()?;
        side_state.expansion_status = final_status;
        side_state.last_error_code = last_error.clone();
        side_state.expanded_at = Some(end_now.clone());
        side_state.updated_at = end_now;
        self.db.upsert_account_side_state(&side_state)?;

        let (new_directed_paths, new_proximity_paths) =
            self.recompute_paths_and_groups(investigation_id, &budget)?;

        Ok(ExpansionOutcome {
            account_id: account_id.to_string(),
            side,
            status: final_status,
            neighbors_discovered,
            requests_used,
            new_directed_paths,
            new_proximity_paths,
            error: last_error,
        })
    }

    pub fn recompute_paths_and_groups(
        &self,
        investigation_id: &str,
        budget: &InvestigationBudget,
    ) -> Result<(usize, usize), DomainError> {
        let identities = self.db.list_investigation_identities(investigation_id)?;
        let target_id = identities
            .iter()
            .find(|i| i.role == InvestigationSide::Target)
            .map(|i| i.account_id.clone());
        let investigator_id = identities
            .iter()
            .find(|i| i.role == InvestigationSide::Investigator)
            .map(|i| i.account_id.clone());

        let (Some(start), Some(end)) = (target_id, investigator_id) else {
            return Ok((0, 0));
        };

        let sides = self.db.list_account_side_states(investigation_id, None)?;
        let account_ids: Vec<String> = sides
            .iter()
            .map(|s| s.account_id.clone())
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();

        let rels = self.db.list_relationships_involving_accounts(&account_ids)?;
        let now = self.clock.now_rfc3339()?;

        let mut graph_edges = Vec::with_capacity(rels.len());
        for rel in rels {
            let obs_list = self.db.list_relationship_observations(&rel.id)?;
            let latest = obs_list
                .iter()
                .max_by(|a, b| a.observed_at.cmp(&b.observed_at));
            let freshness = latest.map_or(FreshnessState::Incomplete, |o| {
                classify_observation_freshness(o, &now, self.freshness_window_seconds)
            });
            graph_edges.push(GraphEdge {
                relationship_id: rel.id,
                source_account_id: rel.source_account_id,
                target_account_id: rel.target_account_id,
                relationship_type: rel.relationship_type,
                direction: rel.direction,
                freshness,
                observed_at: latest.map_or_else(|| now.clone(), |o| o.observed_at.clone()),
                source: latest.map_or_else(|| "unknown".to_string(), |o| o.source.clone()),
            });
        }

        let max_hops = (budget.max_target_depth + budget.max_investigator_depth).max(1) as usize;
        let max_paths = budget.desired_path_count.max(1) as usize;

        let directed_found = find_directed_paths(&graph_edges, &start, &end, max_paths, max_hops);
        let proximity_found =
            find_proximity_paths(&graph_edges, &start, &end, max_paths, max_hops);

        let before_directed = self
            .db
            .list_connection_paths(investigation_id, Some(PathKind::Directed))?
            .len();
        let before_proximity = self
            .db
            .list_connection_paths(investigation_id, Some(PathKind::UndirectedProximity))?
            .len();

        for (kind, found) in [
            (PathKind::Directed, directed_found),
            (PathKind::UndirectedProximity, proximity_found),
        ] {
            for dp in found {
                let hash = compute_path_hash(kind, &dp.nodes, &dp.edges);
                self.db.upsert_connection_path(&ConnectionPath {
                    id: new_id(),
                    investigation_id: investigation_id.to_string(),
                    path_kind: kind,
                    path_hash: hash,
                    hop_count: dp.edges.len() as i64,
                    nodes: dp.nodes,
                    edges: dp.edges,
                    verification_status: dp.verification_status,
                    discovered_at: now.clone(),
                })?;
            }
            let all_kind_paths = self
                .db
                .list_connection_paths(investigation_id, Some(kind))?;
            let groups = compute_independent_path_groups(&all_kind_paths, 5);
            self.db
                .replace_independent_path_groups(investigation_id, kind, &groups, &now)?;
        }

        let after_directed = self
            .db
            .list_connection_paths(investigation_id, Some(PathKind::Directed))?
            .len();
        let after_proximity = self
            .db
            .list_connection_paths(investigation_id, Some(PathKind::UndirectedProximity))?
            .len();

        Ok((
            after_directed.saturating_sub(before_directed),
            after_proximity.saturating_sub(before_proximity),
        ))
    }

    pub fn run_assisted_session(
        &self,
        investigation_id: &str,
        source: &dyn DiscoverySource,
        control: &DiscoveryControl,
    ) -> Result<SessionOutcome, DomainError> {
        let now = self.clock.now_rfc3339()?;
        let budget = self
            .db
            .get_investigation_budget(investigation_id)?
            .unwrap_or_else(|| InvestigationBudget::default_for(investigation_id, now));

        let mut expansions_performed = 0i64;
        let mut requests_used = 0i64;

        let stop_reason = loop {
            if control.is_cancelled() {
                break LayersStopReason::Cancelled;
            }
            if control.is_paused() {
                break LayersStopReason::Paused;
            }

            let existing_directed = self
                .db
                .list_connection_paths(investigation_id, Some(PathKind::Directed))?;
            let existing_proximity = self
                .db
                .list_connection_paths(investigation_id, Some(PathKind::UndirectedProximity))?;
            let total_paths = existing_directed.len().max(existing_proximity.len());

            if budget.stop_on_first_path && total_paths >= 1 {
                break LayersStopReason::FirstPathFound;
            }
            if total_paths >= budget.desired_path_count.max(1) as usize {
                break LayersStopReason::DesiredPathsReached;
            }

            // Per run: earlier runs must not use up this run's budget.
            if expansions_performed >= budget.max_expansions {
                break LayersStopReason::BudgetExpansionsExhausted;
            }
            if requests_used >= budget.max_requests {
                break LayersStopReason::BudgetRequestsExhausted;
            }

            let mut target_cands =
                self.recommend_next_candidates(investigation_id, InvestigationSide::Target, 1)?;
            let mut inv_cands = self.recommend_next_candidates(
                investigation_id,
                InvestigationSide::Investigator,
                1,
            )?;

            let mut combined = Vec::new();
            combined.append(&mut target_cands);
            combined.append(&mut inv_cands);
            sort_candidates(&mut combined, false);

            let Some(best) = combined.into_iter().next() else {
                break LayersStopReason::NoExpandableCandidates;
            };

            let outcome = self.expand_account(
                investigation_id,
                &best.account_id,
                best.side,
                source,
                control,
            )?;
            expansions_performed += 1;
            requests_used += outcome.requests_used;

            let provider_stop = match outcome.error.as_deref() {
                Some("rate_limited") => Some(LayersStopReason::RateLimited),
                // A bad key fails on the very first call; later it is one locked account.
                Some("not_authorized") if expansions_performed == 1 => {
                    Some(LayersStopReason::NotAuthorized)
                }
                _ => None,
            };
            if let Some(reason) = provider_stop {
                // The account was not searched; leave it retryable.
                if let Some(mut state) = self.db.get_account_side_state(
                    investigation_id,
                    &best.account_id,
                    best.side,
                )? {
                    state.expansion_status = ExpansionStatus::Discovered;
                    self.db.upsert_account_side_state(&state)?;
                }
                break reason;
            }

            if outcome.status == ExpansionStatus::PartiallyExpanded
                && self
                    .db
                    .count_distinct_investigation_accounts(investigation_id)?
                    >= budget.max_accounts
            {
                break LayersStopReason::BudgetAccountsExhausted;
            }
        };

        let directed_paths_found = self
            .db
            .list_connection_paths(investigation_id, Some(PathKind::Directed))?
            .len();
        let proximity_paths_found = self
            .db
            .list_connection_paths(investigation_id, Some(PathKind::UndirectedProximity))?
            .len();

        Ok(SessionOutcome {
            expansions_performed,
            requests_used,
            directed_paths_found,
            proximity_paths_found,
            stop_reason,
        })
    }
}
