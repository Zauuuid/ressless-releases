use std::collections::HashSet;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::types::{
    Clock, DiscoveryBudgets, DiscoveryConfig, DiscoveryControl, DiscoverySource, DiscoverySummary,
    NeighborPage, NeighborPageResult, ProgressEvent, StopReason,
};
use crate::domain::{
    Account, AccountObservation, AccountRepository, CollectionJob, CollectionJobState, DomainError,
    ExplorationMode, ExplorationRun, ExplorationRunMember, ExplorationRunRepository,
    ExplorationRunStatus, JobRepository, ObservationRepository, ObservationState, Relationship,
    RelationshipObservation, RelationshipRepository, RunMemberEntityType, ScanCompleteness,
    canonical_account_key, canonical_relationship_key, new_id,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct JobPayload {
    account_id: String,
    depth: i64,
    cursor: Option<String>,
}

pub struct DiscoveryEngine<'a, S> {
    store: &'a S,
    clock: &'a dyn Clock,
}

impl<'a, S> DiscoveryEngine<'a, S>
where
    S: AccountRepository
        + RelationshipRepository
        + ObservationRepository
        + ExplorationRunRepository
        + JobRepository,
{
    pub fn new(store: &'a S, clock: &'a dyn Clock) -> Self {
        Self { store, clock }
    }

    /// Starts a new bounded iterative BFS exploration run from `config.root_account_id`.
    pub fn start_run(
        &self,
        config: &DiscoveryConfig,
        source: &dyn DiscoverySource,
        control: &DiscoveryControl,
        on_progress: &mut dyn FnMut(ProgressEvent),
    ) -> Result<DiscoverySummary, DomainError> {
        if config.budgets.max_depth < 0
            || config.budgets.max_accounts < 1
            || config.budgets.max_edges < 0
            || config.budgets.max_requests < 0
            || config.budgets.max_attempts_per_job < 1
        {
            return Err(DomainError::InvalidInput {
                reason: "discovery budgets must be non-negative (max_accounts >= 1)",
            });
        }

        let _root = self
            .store
            .get_account(&config.root_account_id)?
            .ok_or(DomainError::NotFound)?;

        let now = self.clock.now_rfc3339()?;
        let run_id = new_id();

        let requested_fields_json =
            serde_json::to_string(&config.requested_fields).map_err(|_| DomainError::InvalidInput {
                reason: "failed to serialize requested_fields",
            })?;
        let budgets_json =
            serde_json::to_string(&config.budgets).map_err(|_| DomainError::InvalidInput {
                reason: "failed to serialize budgets",
            })?;

        let run = ExplorationRun {
            id: run_id.clone(),
            investigation_id: config.investigation_id.clone(),
            root_account_id: config.root_account_id.clone(),
            mode: config.mode,
            max_depth: config.budgets.max_depth,
            max_accounts: config.budgets.max_accounts,
            max_edges: config.budgets.max_edges,
            requested_fields_json,
            budgets_json,
            status: ExplorationRunStatus::Running,
            started_at: Some(now.clone()),
            ended_at: None,
            created_at: now.clone(),
        };
        self.store.create_run(&run)?;

        self.store.add_run_member(&ExplorationRunMember {
            id: new_id(),
            run_id: run_id.clone(),
            entity_type: RunMemberEntityType::Account,
            entity_id: config.root_account_id.clone(),
            discovered_depth: 0,
            inclusion_reason: "root".to_string(),
            created_at: now.clone(),
        })?;

        let root_payload = serde_json::to_string(&JobPayload {
            account_id: config.root_account_id.clone(),
            depth: 0,
            cursor: None,
        })
        .map_err(|_| DomainError::StorageFailure)?;

        self.store.enqueue_job(&CollectionJob {
            id: new_id(),
            run_id: run_id.clone(),
            idempotency_key: format!("{run_id}:expand:{}:d0", config.root_account_id),
            job_type: "expand_account".to_string(),
            payload_json: root_payload,
            state: CollectionJobState::Queued,
            attempt_count: 0,
            max_attempts: config.budgets.max_attempts_per_job,
            next_eligible_at: now.clone(),
            last_error_code: None,
            created_at: now.clone(),
            updated_at: now,
        })?;

        self.execute_run(
            &run_id,
            config.mode,
            &config.requested_fields,
            &config.budgets,
            config.freshness_max_age_seconds,
            source,
            control,
            on_progress,
        )
    }

    /// Resumes an existing run after pause or process restart, reclaiming any stale `running` jobs.
    pub fn resume_run(
        &self,
        run_id: &str,
        freshness_max_age_seconds: i64,
        source: &dyn DiscoverySource,
        control: &DiscoveryControl,
        on_progress: &mut dyn FnMut(ProgressEvent),
    ) -> Result<DiscoverySummary, DomainError> {
        let run = self
            .store
            .get_run(run_id)?
            .ok_or(DomainError::NotFound)?;

        let requested_fields: Vec<String> = serde_json::from_str(&run.requested_fields_json)
            .map_err(|_| DomainError::StorageFailure)?;
        let budgets: DiscoveryBudgets =
            serde_json::from_str(&run.budgets_json).map_err(|_| DomainError::StorageFailure)?;

        let now = self.clock.now_rfc3339()?;
        self.store.reclaim_running_jobs(run_id, &now)?;
        self.store
            .update_run_status(run_id, ExplorationRunStatus::Running, None, None)?;

        self.execute_run(
            run_id,
            run.mode,
            &requested_fields,
            &budgets,
            freshness_max_age_seconds,
            source,
            control,
            on_progress,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn execute_run(
        &self,
        run_id: &str,
        mode: ExplorationMode,
        requested_fields: &[String],
        budgets: &DiscoveryBudgets,
        freshness_max_age_seconds: i64,
        source: &dyn DiscoverySource,
        control: &DiscoveryControl,
        on_progress: &mut dyn FnMut(ProgressEvent),
    ) -> Result<DiscoverySummary, DomainError> {
        let started_instant = Instant::now();

        let existing_members = self.store.list_run_members(run_id)?;
        let mut visited_accounts: HashSet<String> = HashSet::new();
        let mut visited_relationships: HashSet<String> = HashSet::new();
        let mut max_depth_reached: i64 = 0;

        for m in existing_members {
            if m.discovered_depth > max_depth_reached {
                max_depth_reached = m.discovered_depth;
            }
            match m.entity_type {
                RunMemberEntityType::Account => {
                    visited_accounts.insert(m.entity_id);
                }
                RunMemberEntityType::Relationship => {
                    visited_relationships.insert(m.entity_id);
                }
            }
        }

        let mut requests_used: i64 = 0;
        let mut cached_reused: usize = 0;
        let mut stale_refreshed: usize = 0;
        let mut new_relationships: usize = 0;
        let mut absent_in_complete_scan: usize = 0;
        let mut inaccessible_or_unknown: usize = 0;
        let mut stop_reason = StopReason::Completed;

        'bfs: loop {
            if control.is_cancelled() {
                stop_reason = StopReason::Cancelled;
                break 'bfs;
            }
            if control.is_paused() {
                stop_reason = StopReason::Paused;
                break 'bfs;
            }
            if let Some(max_ms) = budgets.max_elapsed_ms
                && started_instant.elapsed().as_millis() as u64 >= max_ms
            {
                stop_reason = StopReason::TimeBudgetExhausted;
                break 'bfs;
            }

            let queued_jobs = self
                .store
                .list_run_jobs_by_state(run_id, &[CollectionJobState::Queued])?;
            if queued_jobs.is_empty() {
                break 'bfs;
            }

            for job in queued_jobs {
                if control.is_cancelled() {
                    stop_reason = StopReason::Cancelled;
                    break 'bfs;
                }
                if control.is_paused() {
                    stop_reason = StopReason::Paused;
                    break 'bfs;
                }
                if let Some(max_ms) = budgets.max_elapsed_ms
                    && started_instant.elapsed().as_millis() as u64 >= max_ms
                {
                    stop_reason = StopReason::TimeBudgetExhausted;
                    break 'bfs;
                }

                let payload: JobPayload =
                    serde_json::from_str(&job.payload_json).map_err(|_| DomainError::StorageFailure)?;
                if payload.depth > max_depth_reached {
                    max_depth_reached = payload.depth;
                }

                let now = self.clock.now_rfc3339()?;
                self.store.update_job_state(
                    &job.id,
                    CollectionJobState::Running,
                    job.attempt_count,
                    &now,
                    None,
                    &now,
                )?;

                if payload.depth >= budgets.max_depth {
                    self.store.update_job_state(
                        &job.id,
                        CollectionJobState::Completed,
                        job.attempt_count,
                        &now,
                        None,
                        &now,
                    )?;
                    continue;
                }

                let account = self
                    .store
                    .get_account(&payload.account_id)?
                    .ok_or(DomainError::NotFound)?;

                let prior_outgoing = self
                    .store
                    .list_relationships_from_account(&account.id, None)?;

                let use_cached = match mode {
                    ExplorationMode::Instant => true,
                    ExplorationMode::Refresh => {
                        !prior_outgoing.is_empty()
                            && is_fresh(&prior_outgoing, &now, freshness_max_age_seconds)?
                    }
                    ExplorationMode::FullRecheck => false,
                };

                if use_cached {
                    cached_reused += 1;
                    let is_fresh_cache = !prior_outgoing.is_empty()
                        && is_fresh(&prior_outgoing, &now, freshness_max_age_seconds)?;
                    let reason = if is_fresh_cache {
                        "cached_instant"
                    } else {
                        "cached_stale"
                    };

                    for rel in prior_outgoing {
                        if visited_relationships.len() as i64 >= budgets.max_edges
                            && !visited_relationships.contains(&rel.id)
                        {
                            stop_reason = StopReason::MaxEdgesReached;
                            self.store.update_job_state(
                                &job.id,
                                CollectionJobState::Completed,
                                job.attempt_count,
                                &now,
                                None,
                                &now,
                            )?;
                            break 'bfs;
                        }

                        if visited_relationships.insert(rel.id.clone()) {
                            self.store.add_run_member(&ExplorationRunMember {
                                id: new_id(),
                                run_id: run_id.to_string(),
                                entity_type: RunMemberEntityType::Relationship,
                                entity_id: rel.id.clone(),
                                discovered_depth: payload.depth + 1,
                                inclusion_reason: reason.to_string(),
                                created_at: now.clone(),
                            })?;
                        }

                        let neighbor_id = rel.target_account_id.clone();
                        if !visited_accounts.contains(&neighbor_id) {
                            if visited_accounts.len() as i64 >= budgets.max_accounts {
                                stop_reason = StopReason::MaxAccountsReached;
                                self.store.update_job_state(
                                    &job.id,
                                    CollectionJobState::Completed,
                                    job.attempt_count,
                                    &now,
                                    None,
                                    &now,
                                )?;
                                break 'bfs;
                            }
                            visited_accounts.insert(neighbor_id.clone());
                            if payload.depth + 1 > max_depth_reached {
                                max_depth_reached = payload.depth + 1;
                            }
                            self.store.add_run_member(&ExplorationRunMember {
                                id: new_id(),
                                run_id: run_id.to_string(),
                                entity_type: RunMemberEntityType::Account,
                                entity_id: neighbor_id.clone(),
                                discovered_depth: payload.depth + 1,
                                inclusion_reason: reason.to_string(),
                                created_at: now.clone(),
                            })?;
                            self.enqueue_neighbor_job(
                                run_id,
                                &neighbor_id,
                                payload.depth + 1,
                                budgets.max_depth,
                                budgets.max_attempts_per_job,
                                &now,
                            )?;
                        }
                    }

                    self.store.update_job_state(
                        &job.id,
                        CollectionJobState::Completed,
                        job.attempt_count,
                        &now,
                        None,
                        &now,
                    )?;
                } else {
                    if mode == ExplorationMode::Refresh && !prior_outgoing.is_empty() {
                        stale_refreshed += 1;
                    }

                    let mut cursor = payload.cursor.clone();
                    let mut all_pages_complete = true;
                    let mut seen_rel_keys: HashSet<String> = HashSet::new();
                    let mut retryable_err: Option<&'static str> = None;
                    let mut hard_stop: Option<StopReason> = None;

                    loop {
                        if control.is_cancelled() {
                            all_pages_complete = false;
                            hard_stop = Some(StopReason::Cancelled);
                            break;
                        }
                        if control.is_paused() {
                            all_pages_complete = false;
                            hard_stop = Some(StopReason::Paused);
                            break;
                        }
                        if requests_used >= budgets.max_requests {
                            all_pages_complete = false;
                            hard_stop = Some(StopReason::MaxRequestsReached);
                            break;
                        }

                        requests_used += 1;
                        let page_res =
                            source.fetch_neighbors(&account, requested_fields, cursor.as_deref());

                        match page_res {
                            NeighborPageResult::Page(page) => {
                                if page.completeness != ScanCompleteness::Complete {
                                    all_pages_complete = false;
                                }

                                let process_outcome = self.process_page(
                                    run_id,
                                    &account,
                                    payload.depth,
                                    &page,
                                    source.source_id(),
                                    budgets,
                                    &now,
                                    &mut visited_accounts,
                                    &mut visited_relationships,
                                    &mut seen_rel_keys,
                                    &mut new_relationships,
                                    &mut max_depth_reached,
                                )?;

                                if let Some(budget_stop) = process_outcome {
                                    all_pages_complete = false;
                                    hard_stop = Some(budget_stop);
                                    break;
                                }

                                if let Some(next_c) = page.next_cursor {
                                    cursor = Some(next_c);
                                } else {
                                    break;
                                }
                            }
                            NeighborPageResult::NotAuthorized {
                                authorization_scope,
                                reason: _,
                            } => {
                                all_pages_complete = false;
                                inaccessible_or_unknown += 1;
                                self.store.record_account_observation(&AccountObservation {
                                    id: new_id(),
                                    account_id: account.id.clone(),
                                    run_id: Some(run_id.to_string()),
                                    field_name: "neighbors".to_string(),
                                    field_value_json: None,
                                    source: source.source_id().to_string(),
                                    authorization_scope,
                                    observation_state: ObservationState::NotAuthorized,
                                    scan_completeness: ScanCompleteness::Failed,
                                    freshness_policy: "connector_defined".to_string(),
                                    observed_at: now.clone(),
                                    last_checked_at: now.clone(),
                                    created_at: now.clone(),
                                })?;
                                self.store.update_job_state(
                                    &job.id,
                                    CollectionJobState::Failed,
                                    job.attempt_count + 1,
                                    &now,
                                    Some("not_authorized"),
                                    &now,
                                )?;
                                break;
                            }
                            NeighborPageResult::Unavailable { reason: _ } => {
                                all_pages_complete = false;
                                retryable_err = Some("source_unavailable");
                                break;
                            }
                            NeighborPageResult::TransientFailure { error_code } => {
                                all_pages_complete = false;
                                retryable_err = Some(error_code);
                                break;
                            }
                        }
                    }

                    if let Some(err_code) = retryable_err {
                        let next_attempt = job.attempt_count + 1;
                        if next_attempt < job.max_attempts {
                            self.store.update_job_state(
                                &job.id,
                                CollectionJobState::Queued,
                                next_attempt,
                                &now,
                                Some(err_code),
                                &now,
                            )?;
                        } else {
                            inaccessible_or_unknown += 1;
                            self.store.record_account_observation(&AccountObservation {
                                id: new_id(),
                                account_id: account.id.clone(),
                                run_id: Some(run_id.to_string()),
                                field_name: "neighbors".to_string(),
                                field_value_json: None,
                                source: source.source_id().to_string(),
                                authorization_scope: "unknown".to_string(),
                                observation_state: ObservationState::Unavailable,
                                scan_completeness: ScanCompleteness::Failed,
                                freshness_policy: "connector_defined".to_string(),
                                observed_at: now.clone(),
                                last_checked_at: now.clone(),
                                created_at: now.clone(),
                            })?;
                            self.store.update_job_state(
                                &job.id,
                                CollectionJobState::Failed,
                                next_attempt,
                                &now,
                                Some(err_code),
                                &now,
                            )?;
                        }
                    } else if all_pages_complete {
                        // Only a complete, authorized scan may record ObservedAbsentCompleteScan.
                        for prior in prior_outgoing {
                            if !seen_rel_keys.contains(&prior.canonical_key) {
                                self.store.update_relationship_check_times(
                                    &prior.id,
                                    None,
                                    &now,
                                )?;
                                self.store.record_relationship_observation(
                                    &RelationshipObservation {
                                        id: new_id(),
                                        relationship_id: prior.id.clone(),
                                        run_id: Some(run_id.to_string()),
                                        source: source.source_id().to_string(),
                                        authorization_scope: "complete_scan".to_string(),
                                        observation_state:
                                            ObservationState::ObservedAbsentCompleteScan,
                                        scan_completeness: ScanCompleteness::Complete,
                                        observed_at: now.clone(),
                                        created_at: now.clone(),
                                    },
                                )?;
                                absent_in_complete_scan += 1;
                            }
                        }

                        self.store.update_job_state(
                            &job.id,
                            CollectionJobState::Completed,
                            job.attempt_count,
                            &now,
                            None,
                            &now,
                        )?;
                    } else if hard_stop == Some(StopReason::Paused)
                        || hard_stop == Some(StopReason::Cancelled)
                    {
                        self.store.update_job_state(
                            &job.id,
                            CollectionJobState::Queued,
                            job.attempt_count,
                            &now,
                            None,
                            &now,
                        )?;
                    } else if hard_stop.is_some() {
                        self.store.update_job_state(
                            &job.id,
                            CollectionJobState::Completed,
                            job.attempt_count,
                            &now,
                            None,
                            &now,
                        )?;
                    }

                    if let Some(reason) = hard_stop {
                        stop_reason = reason;
                        let remaining = self
                            .store
                            .list_run_jobs_by_state(run_id, &[CollectionJobState::Queued])?
                            .len();
                        on_progress(ProgressEvent {
                            run_id: run_id.to_string(),
                            status: ExplorationRunStatus::Running,
                            current_depth: payload.depth,
                            accounts_discovered: visited_accounts.len(),
                            relationships_discovered: visited_relationships.len(),
                            requests_used,
                            queued_jobs: remaining,
                            stop_reason: Some(reason),
                        });
                        break 'bfs;
                    }
                }

                let remaining = self
                    .store
                    .list_run_jobs_by_state(run_id, &[CollectionJobState::Queued])?
                    .len();
                on_progress(ProgressEvent {
                    run_id: run_id.to_string(),
                    status: ExplorationRunStatus::Running,
                    current_depth: payload.depth,
                    accounts_discovered: visited_accounts.len(),
                    relationships_discovered: visited_relationships.len(),
                    requests_used,
                    queued_jobs: remaining,
                    stop_reason: None,
                });
            }
        }

        let final_status = match stop_reason {
            StopReason::Paused => ExplorationRunStatus::Paused,
            StopReason::Cancelled => ExplorationRunStatus::Cancelled,
            _ => ExplorationRunStatus::Completed,
        };
        let end_now = self.clock.now_rfc3339()?;
        let ended_at = if final_status == ExplorationRunStatus::Paused {
            None
        } else {
            Some(end_now.as_str())
        };
        self.store
            .update_run_status(run_id, final_status, None, ended_at)?;

        Ok(DiscoverySummary {
            run_id: run_id.to_string(),
            status: final_status,
            stop_reason,
            accounts_discovered: visited_accounts.len(),
            relationships_discovered: visited_relationships.len(),
            requests_used,
            cached_reused,
            stale_refreshed,
            new_relationships,
            absent_in_complete_scan,
            inaccessible_or_unknown,
            max_depth_reached,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn process_page(
        &self,
        run_id: &str,
        source_account: &Account,
        depth: i64,
        page: &NeighborPage,
        source_id: &str,
        budgets: &DiscoveryBudgets,
        now: &str,
        visited_accounts: &mut HashSet<String>,
        visited_relationships: &mut HashSet<String>,
        seen_rel_keys: &mut HashSet<String>,
        new_relationships: &mut usize,
        max_depth_reached: &mut i64,
    ) -> Result<Option<StopReason>, DomainError> {
        for neighbor in &page.neighbors {
            let neighbor_key = canonical_account_key(
                &neighbor.platform,
                neighbor.platform_account_id.as_deref(),
                neighbor.primary_handle.as_deref(),
            )?;

            let existing_acc = self.store.get_account_by_canonical_key(&neighbor_key)?;
            let is_new_for_run = existing_acc
                .as_ref()
                .map(|a| !visited_accounts.contains(&a.id))
                .unwrap_or(true);

            if is_new_for_run && visited_accounts.len() as i64 >= budgets.max_accounts {
                return Ok(Some(StopReason::MaxAccountsReached));
            }

            let target_acc = self.store.upsert_account(&Account {
                id: new_id(),
                platform: neighbor.platform.trim().to_ascii_lowercase(),
                platform_account_id: neighbor.platform_account_id.clone(),
                canonical_key: neighbor_key,
                primary_handle: neighbor.primary_handle.clone(),
                display_name: neighbor.display_name.clone(),
                created_at: now.to_string(),
                updated_at: now.to_string(),
            })?;

            let rel_key = canonical_relationship_key(
                &source_account.id,
                &target_acc.id,
                &neighbor.relationship_type,
                neighbor.direction,
            )?;
            seen_rel_keys.insert(rel_key.clone());

            let existing_rel = self.store.get_relationship_by_canonical_key(&rel_key)?;
            let is_new_rel_for_run = existing_rel
                .as_ref()
                .map(|r| !visited_relationships.contains(&r.id))
                .unwrap_or(true);

            if is_new_rel_for_run && visited_relationships.len() as i64 >= budgets.max_edges {
                return Ok(Some(StopReason::MaxEdgesReached));
            }

            let is_brand_new_rel = existing_rel.is_none();
            let rel_id = if let Some(ref existing) = existing_rel {
                self.store.update_relationship_check_times(
                    &existing.id,
                    Some(now),
                    now,
                )?;
                existing.id.clone()
            } else {
                let id = new_id();
                self.store.upsert_relationship(&Relationship {
                    id: id.clone(),
                    source_account_id: source_account.id.clone(),
                    target_account_id: target_acc.id.clone(),
                    relationship_type: neighbor.relationship_type.trim().to_ascii_lowercase(),
                    direction: neighbor.direction,
                    canonical_key: rel_key,
                    first_seen_at: now.to_string(),
                    last_seen_at: Some(now.to_string()),
                    last_checked_at: Some(now.to_string()),
                    created_at: now.to_string(),
                })?;
                id
            };

            if is_brand_new_rel {
                *new_relationships += 1;
            }

            self.store
                .record_relationship_observation(&RelationshipObservation {
                    id: new_id(),
                    relationship_id: rel_id.clone(),
                    run_id: Some(run_id.to_string()),
                    source: source_id.to_string(),
                    authorization_scope: page.authorization_scope.clone(),
                    observation_state: ObservationState::ObservedPresent,
                    scan_completeness: page.completeness,
                    observed_at: now.to_string(),
                    created_at: now.to_string(),
                })?;

            if visited_relationships.insert(rel_id.clone()) {
                self.store.add_run_member(&ExplorationRunMember {
                    id: new_id(),
                    run_id: run_id.to_string(),
                    entity_type: RunMemberEntityType::Relationship,
                    entity_id: rel_id,
                    discovered_depth: depth + 1,
                    inclusion_reason: neighbor.relationship_type.clone(),
                    created_at: now.to_string(),
                })?;
            }

            if visited_accounts.insert(target_acc.id.clone()) {
                if depth + 1 > *max_depth_reached {
                    *max_depth_reached = depth + 1;
                }
                self.store.add_run_member(&ExplorationRunMember {
                    id: new_id(),
                    run_id: run_id.to_string(),
                    entity_type: RunMemberEntityType::Account,
                    entity_id: target_acc.id.clone(),
                    discovered_depth: depth + 1,
                    inclusion_reason: neighbor.relationship_type.clone(),
                    created_at: now.to_string(),
                })?;
                self.enqueue_neighbor_job(
                    run_id,
                    &target_acc.id,
                    depth + 1,
                    budgets.max_depth,
                    budgets.max_attempts_per_job,
                    now,
                )?;
            }
        }
        Ok(None)
    }

    fn enqueue_neighbor_job(
        &self,
        run_id: &str,
        account_id: &str,
        depth: i64,
        max_depth: i64,
        max_attempts: i64,
        now: &str,
    ) -> Result<(), DomainError> {
        if depth >= max_depth {
            return Ok(());
        }
        let payload = serde_json::to_string(&JobPayload {
            account_id: account_id.to_string(),
            depth,
            cursor: None,
        })
        .map_err(|_| DomainError::StorageFailure)?;

        self.store.enqueue_job(&CollectionJob {
            id: new_id(),
            run_id: run_id.to_string(),
            idempotency_key: format!("{run_id}:expand:{account_id}:d{depth}"),
            job_type: "expand_account".to_string(),
            payload_json: payload,
            state: CollectionJobState::Queued,
            attempt_count: 0,
            max_attempts,
            next_eligible_at: now.to_string(),
            last_error_code: None,
            created_at: now.to_string(),
            updated_at: now.to_string(),
        })
    }
}

fn is_fresh(
    relationships: &[Relationship],
    now_rfc3339: &str,
    max_age_seconds: i64,
) -> Result<bool, DomainError> {
    if max_age_seconds < 0 {
        return Ok(false);
    }
    let now_dt = OffsetDateTime::parse(now_rfc3339, &Rfc3339).map_err(|_| {
        DomainError::InvalidInput {
            reason: "invalid RFC3339 timestamp",
        }
    })?;

    for rel in relationships {
        let Some(ref checked_str) = rel.last_checked_at else {
            return Ok(false);
        };
        let checked_dt = OffsetDateTime::parse(checked_str, &Rfc3339).map_err(|_| {
            DomainError::InvalidInput {
                reason: "invalid stored last_checked_at timestamp",
            }
        })?;
        let age = (now_dt - checked_dt).whole_seconds();
        if age > max_age_seconds {
            return Ok(false);
        }
    }
    Ok(true)
}
