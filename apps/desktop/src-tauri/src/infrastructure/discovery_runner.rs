use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::domain::{
    Account, AccountRepository, AuditEvent, AuditRepository, DiscoveredNeighbor, DiscoveryBudgets,
    DiscoveryConfig, DiscoveryControl, DiscoveryEngine, DiscoverySummary, DomainError,
    ExplorationMode, ExplorationRunRepository, ExplorationRunStatus, JobRepository,
    ProgressEvent, RelationshipDirection, ScanCompleteness, Snapshot, SnapshotEvidenceRepository,
    StopReason, SystemClock, new_id, now_utc_rfc3339,
};
use crate::infrastructure::connectors::{
    Connector, ConnectorDiscoveryAdapter, ConnectorPage, ManualImportConnector, RateBudgetPolicy,
    SyntheticMockConnector, SystemMillisClock,
};
use crate::infrastructure::database::Database;
use crate::infrastructure::security::validate_import_bytes;

pub type ProgressEmitter = Arc<dyn Fn(&DiscoveryJobStatus) + Send + Sync>;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartDiscoveryInput {
    pub investigation_id: String,
    pub root_account_id: String,
    pub mode: String,
    pub max_depth: i64,
    pub source_kind: String,
    pub import_file_name: Option<String>,
    pub import_content: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveryJobStatus {
    pub run_id: Option<String>,
    pub investigation_id: String,
    pub status: String,
    pub progress_pct: u8,
    pub current_depth: i64,
    pub accounts_discovered: usize,
    pub relationships_discovered: usize,
    pub requests_used: i64,
    pub queued_jobs: usize,
    pub stop_reason: Option<String>,
    pub source_id: String,
    pub error_message: Option<String>,
}

impl DiscoveryJobStatus {
    pub fn idle(investigation_id: &str) -> Self {
        Self {
            run_id: None,
            investigation_id: investigation_id.to_string(),
            status: "idle".to_string(),
            progress_pct: 0,
            current_depth: 0,
            accounts_discovered: 0,
            relationships_discovered: 0,
            requests_used: 0,
            queued_jobs: 0,
            stop_reason: None,
            source_id: "manual_user_import".to_string(),
            error_message: None,
        }
    }
}

#[derive(Clone)]
struct StoredSourceSpec {
    source_kind: String,
    import_file_name: Option<String>,
    import_content: Option<String>,
    root_account: Account,
    freshness_max_age_seconds: i64,
}

struct ActiveRunEntry {
    control: DiscoveryControl,
    status: DiscoveryJobStatus,
    source_spec: StoredSourceSpec,
}

#[derive(Default)]
pub struct DiscoveryJobManager {
    runs: Arc<Mutex<HashMap<String, ActiveRunEntry>>>,
}

impl DiscoveryJobManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Reclaims any `running` runs/jobs left behind by an unclean app exit.
    pub fn reclaim_stale_runs(&self, db: &Database) -> Result<usize, DomainError> {
        let now = now_utc_rfc3339()?;
        let running = db.list_running_runs()?;
        let mut reclaimed = 0usize;
        for run in running {
            let _ = db.reclaim_running_jobs(&run.id, &now)?;
            let _ = db.update_run_status(&run.id, ExplorationRunStatus::Paused, None, None)?;
            reclaimed += 1;
        }
        Ok(reclaimed)
    }

    pub fn start_job(
        &self,
        db: Arc<Database>,
        input: StartDiscoveryInput,
        emit: Option<ProgressEmitter>,
    ) -> Result<DiscoveryJobStatus, String> {
        if let Ok(guard) = self.runs.lock()
            && let Some(existing) = guard.get(&input.investigation_id)
            && existing.status.status == "running"
        {
            return Err("A discovery job is already running for this investigation.".to_string());
        }

        let root_account = db
            .get_account(&input.root_account_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "Selected starting account was not found.".to_string())?;

        let source_spec = StoredSourceSpec {
            source_kind: input.source_kind.clone(),
            import_file_name: input.import_file_name.clone(),
            import_content: input.import_content.clone(),
            root_account: root_account.clone(),
            freshness_max_age_seconds: 86_400,
        };

        // Validate and construct connector synchronously before spawning so invalid imports fail fast.
        let connector = build_connector(&source_spec)?;
        let source_id = connector.metadata().connector_id.clone();

        let mode = ExplorationMode::from_str(&input.mode).unwrap_or(ExplorationMode::Refresh);
        let max_depth = input.max_depth.clamp(1, 3);
        let config = DiscoveryConfig {
            investigation_id: input.investigation_id.clone(),
            root_account_id: input.root_account_id.clone(),
            mode,
            requested_fields: vec!["handle".to_string(), "display_name".to_string()],
            budgets: DiscoveryBudgets {
                max_depth,
                max_accounts: 200,
                max_edges: 500,
                max_requests: 200,
                max_elapsed_ms: None,
                max_attempts_per_job: 3,
            },
            freshness_max_age_seconds: 86_400,
        };

        let control = DiscoveryControl::new();
        let initial_status = DiscoveryJobStatus {
            run_id: None,
            investigation_id: input.investigation_id.clone(),
            status: "running".to_string(),
            progress_pct: 5,
            current_depth: 0,
            accounts_discovered: 0,
            relationships_discovered: 0,
            requests_used: 0,
            queued_jobs: 1,
            stop_reason: None,
            source_id: source_id.clone(),
            error_message: None,
        };

        {
            let mut guard = self
                .runs
                .lock()
                .map_err(|_| "Job state lock poisoned.".to_string())?;
            guard.insert(
                input.investigation_id.clone(),
                ActiveRunEntry {
                    control: control.clone(),
                    status: initial_status.clone(),
                    source_spec: source_spec.clone(),
                },
            );
        }

        if let Some(ref emitter) = emit {
            emitter(&initial_status);
        }

        let runs_map = Arc::clone(&self.runs);
        let inv_id = input.investigation_id.clone();
        std::thread::spawn(move || {
            let adapter =
                ConnectorDiscoveryAdapter::new(connector, Arc::new(SystemMillisClock));
            let engine = DiscoveryEngine::new(db.as_ref(), &SystemClock);
            let mut on_progress = |ev: ProgressEvent| {
                let status = status_from_progress(&inv_id, &source_id, &ev);
                if let Ok(mut guard) = runs_map.lock()
                    && let Some(entry) = guard.get_mut(&inv_id)
                {
                    entry.status = status.clone();
                }
                if let Some(ref emitter) = emit {
                    emitter(&status);
                }
            };

            let outcome = engine.start_run(&config, &adapter, &control, &mut on_progress);
            finalize_run_outcome(
                db.as_ref(),
                &runs_map,
                &inv_id,
                &source_id,
                outcome,
                emit.as_ref(),
            );
        });

        Ok(initial_status)
    }

    pub fn pause_job(
        &self,
        db: &Database,
        investigation_id: &str,
    ) -> Result<DiscoveryJobStatus, String> {
        let mut guard = self
            .runs
            .lock()
            .map_err(|_| "Job state lock poisoned.".to_string())?;
        if let Some(entry) = guard.get_mut(investigation_id) {
            entry.control.pause();
            if entry.status.status == "running" {
                entry.status.status = "paused".to_string();
                entry.status.stop_reason = Some("paused".to_string());
                if let Some(ref run_id) = entry.status.run_id {
                    let _ = db.update_run_status(
                        run_id,
                        ExplorationRunStatus::Paused,
                        None,
                        None,
                    );
                }
            }
            return Ok(entry.status.clone());
        }
        Err("No active discovery job found for this investigation.".to_string())
    }

    pub fn resume_job(
        &self,
        db: Arc<Database>,
        investigation_id: &str,
        emit: Option<ProgressEmitter>,
    ) -> Result<DiscoveryJobStatus, String> {
        let (run_id, control, source_spec, mut status) = {
            let mut guard = self
                .runs
                .lock()
                .map_err(|_| "Job state lock poisoned.".to_string())?;
            let entry = guard
                .get_mut(investigation_id)
                .ok_or_else(|| "No paused discovery job found to resume.".to_string())?;
            let rid = entry
                .status
                .run_id
                .clone()
                .ok_or_else(|| "Discovery run ID is not yet initialized.".to_string())?;
            entry.control.resume();
            entry.status.status = "running".to_string();
            entry.status.stop_reason = None;
            (
                rid,
                entry.control.clone(),
                entry.source_spec.clone(),
                entry.status.clone(),
            )
        };

        let connector = build_connector(&source_spec)?;
        let source_id = connector.metadata().connector_id.clone();
        status.source_id = source_id.clone();

        if let Some(ref emitter) = emit {
            emitter(&status);
        }

        let runs_map = Arc::clone(&self.runs);
        let inv_id = investigation_id.to_string();
        std::thread::spawn(move || {
            let adapter =
                ConnectorDiscoveryAdapter::new(connector, Arc::new(SystemMillisClock));
            let engine = DiscoveryEngine::new(db.as_ref(), &SystemClock);
            let mut on_progress = |ev: ProgressEvent| {
                let st = status_from_progress(&inv_id, &source_id, &ev);
                if let Ok(mut guard) = runs_map.lock()
                    && let Some(entry) = guard.get_mut(&inv_id)
                {
                    entry.status = st.clone();
                }
                if let Some(ref emitter) = emit {
                    emitter(&st);
                }
            };

            let outcome = engine.resume_run(
                &run_id,
                source_spec.freshness_max_age_seconds,
                &adapter,
                &control,
                &mut on_progress,
            );
            finalize_run_outcome(
                db.as_ref(),
                &runs_map,
                &inv_id,
                &source_id,
                outcome,
                emit.as_ref(),
            );
        });

        Ok(status)
    }

    pub fn cancel_job(
        &self,
        db: &Database,
        investigation_id: &str,
    ) -> Result<DiscoveryJobStatus, String> {
        let mut guard = self
            .runs
            .lock()
            .map_err(|_| "Job state lock poisoned.".to_string())?;
        if let Some(entry) = guard.get_mut(investigation_id) {
            entry.control.cancel();
            entry.status.status = "cancelled".to_string();
            entry.status.stop_reason = Some("cancelled".to_string());
            if let Some(ref run_id) = entry.status.run_id {
                let now = now_utc_rfc3339().ok();
                let _ = db.update_run_status(
                    run_id,
                    ExplorationRunStatus::Cancelled,
                    None,
                    now.as_deref(),
                );
            }
            return Ok(entry.status.clone());
        }
        Err("No active discovery job found to cancel.".to_string())
    }

    pub fn get_status(
        &self,
        db: &Database,
        investigation_id: &str,
    ) -> Result<DiscoveryJobStatus, String> {
        if let Ok(guard) = self.runs.lock()
            && let Some(entry) = guard.get(investigation_id)
        {
            return Ok(entry.status.clone());
        }

        let runs = db
            .list_runs_for_investigation(investigation_id)
            .map_err(|e| e.to_string())?;
        if let Some(latest) = runs.first() {
            let members = db.list_run_members(&latest.id).map_err(|e| e.to_string())?;
            let accounts_discovered = members
                .iter()
                .filter(|m| {
                    matches!(m.entity_type, crate::domain::RunMemberEntityType::Account)
                        && m.discovered_depth > 0
                })
                .count();
            let relationships_discovered = members
                .iter()
                .filter(|m| {
                    matches!(
                        m.entity_type,
                        crate::domain::RunMemberEntityType::Relationship
                    )
                })
                .count();
            let progress_pct = match latest.status {
                ExplorationRunStatus::Completed => 100,
                ExplorationRunStatus::Paused => 50,
                ExplorationRunStatus::Running => 50,
                _ => 0,
            };
            return Ok(DiscoveryJobStatus {
                run_id: Some(latest.id.clone()),
                investigation_id: investigation_id.to_string(),
                status: latest.status.as_str().to_string(),
                progress_pct,
                current_depth: latest.max_depth,
                accounts_discovered,
                relationships_discovered,
                requests_used: 0,
                queued_jobs: 0,
                stop_reason: None,
                source_id: "local_record".to_string(),
                error_message: None,
            });
        }

        Ok(DiscoveryJobStatus::idle(investigation_id))
    }
}

fn status_from_progress(
    investigation_id: &str,
    source_id: &str,
    ev: &ProgressEvent,
) -> DiscoveryJobStatus {
    let progress_pct = match ev.status {
        ExplorationRunStatus::Completed => 100,
        _ => {
            let total = (ev.requests_used.max(0) as usize) + ev.queued_jobs;
            if total == 0 {
                10
            } else {
                let pct = (ev.requests_used.max(1) as usize * 95) / total.max(1);
                (pct.clamp(5, 95)) as u8
            }
        }
    };
    DiscoveryJobStatus {
        run_id: Some(ev.run_id.clone()),
        investigation_id: investigation_id.to_string(),
        status: ev.status.as_str().to_string(),
        progress_pct,
        current_depth: ev.current_depth,
        accounts_discovered: ev.accounts_discovered,
        relationships_discovered: ev.relationships_discovered,
        requests_used: ev.requests_used,
        queued_jobs: ev.queued_jobs,
        stop_reason: ev
            .stop_reason
            .and_then(|s| serde_json::to_value(s).ok())
            .and_then(|v| v.as_str().map(str::to_string)),
        source_id: source_id.to_string(),
        error_message: None,
    }
}

fn finalize_run_outcome(
    db: &Database,
    runs_map: &Arc<Mutex<HashMap<String, ActiveRunEntry>>>,
    inv_id: &str,
    source_id: &str,
    outcome: Result<DiscoverySummary, DomainError>,
    emit: Option<&ProgressEmitter>,
) {
    let final_status = match outcome {
        Ok(summary) => {
            let pct = match summary.status {
                ExplorationRunStatus::Completed => 100,
                ExplorationRunStatus::Paused => 60,
                _ => 100,
            };
            let stop_str = match summary.stop_reason {
                StopReason::Completed => "completed",
                StopReason::Cancelled => "cancelled",
                StopReason::Paused => "paused",
                StopReason::MaxAccountsReached => "max_accounts_reached",
                StopReason::MaxEdgesReached => "max_edges_reached",
                StopReason::MaxRequestsReached => "max_requests_reached",
                StopReason::TimeBudgetExhausted => "time_budget_exhausted",
                StopReason::NotAuthorized => "not_authorized",
                StopReason::SourceUnavailable => "source_unavailable",
            };

            // Record truthful snapshot, SHA-256 evidence item, and audit event
            if let Ok(now) = now_utc_rfc3339() {
                let snapshot_id = new_id();
                let summary_json = serde_json::json!({
                    "runId": summary.run_id,
                    "source": source_id,
                    "status": summary.status.as_str(),
                    "stopReason": stop_str,
                    "accountsDiscovered": summary.accounts_discovered,
                    "relationshipsDiscovered": summary.relationships_discovered,
                    "requestsUsed": summary.requests_used,
                })
                .to_string();

                let _ = db.create_snapshot(&Snapshot {
                    id: snapshot_id.clone(),
                    investigation_id: inv_id.to_string(),
                    run_id: Some(summary.run_id.clone()),
                    schema_version: "1.0.0".to_string(),
                    source_reference: source_id.to_string(),
                    summary_json: summary_json.clone(),
                    created_at: now.clone(),
                });

                let digest = Sha256::digest(summary_json.as_bytes());
                let mut hex = String::with_capacity(64);
                for b in digest.as_slice() {
                    let _ = write!(&mut hex, "{b:02x}");
                }

                let _ = db.add_evidence_item(&EvidenceItem_from_run(
                    inv_id,
                    &snapshot_id,
                    source_id,
                    &hex,
                    &now,
                    summary.accounts_discovered,
                    summary.relationships_discovered,
                ));

                let _ = db.record_audit_event(&AuditEvent {
                    id: new_id(),
                    actor: "local_user".to_string(),
                    action: "discovery_run_finished".to_string(),
                    target_type: "investigation".to_string(),
                    target_id: inv_id.to_string(),
                    details_json: summary_json,
                    created_at: now,
                });
            }

            DiscoveryJobStatus {
                run_id: Some(summary.run_id),
                investigation_id: inv_id.to_string(),
                status: summary.status.as_str().to_string(),
                progress_pct: pct,
                current_depth: summary.max_depth_reached,
                accounts_discovered: summary.accounts_discovered,
                relationships_discovered: summary.relationships_discovered,
                requests_used: summary.requests_used,
                queued_jobs: 0,
                stop_reason: Some(stop_str.to_string()),
                source_id: source_id.to_string(),
                error_message: None,
            }
        }
        Err(err) => DiscoveryJobStatus {
            run_id: None,
            investigation_id: inv_id.to_string(),
            status: "failed".to_string(),
            progress_pct: 0,
            current_depth: 0,
            accounts_discovered: 0,
            relationships_discovered: 0,
            requests_used: 0,
            queued_jobs: 0,
            stop_reason: Some("error".to_string()),
            source_id: source_id.to_string(),
            error_message: Some(err.to_string()),
        },
    };

    if let Ok(mut guard) = runs_map.lock()
        && let Some(entry) = guard.get_mut(inv_id)
    {
        entry.status = final_status.clone();
    }
    if let Some(emitter) = emit {
        emitter(&final_status);
    }
}

#[allow(non_snake_case)]
fn EvidenceItem_from_run(
    investigation_id: &str,
    snapshot_id: &str,
    source_id: &str,
    sha256_hex: &str,
    now: &str,
    accounts_discovered: usize,
    relationships_discovered: usize,
) -> crate::domain::EvidenceItem {
    crate::domain::EvidenceItem {
        id: new_id(),
        investigation_id: investigation_id.to_string(),
        snapshot_id: Some(snapshot_id.to_string()),
        item_type: "discovery_run_record".to_string(),
        content_hash: format!("sha256:{sha256_hex}"),
        source_uri: Some(format!("connector://{source_id}")),
        custody_notes: Some(format!(
            "Recorded from {source_id} ({accounts_discovered} accounts, {relationships_discovered} relationships)."
        )),
        observed_at: now.to_string(),
        created_at: now.to_string(),
    }
}

fn build_connector(spec: &StoredSourceSpec) -> Result<Arc<dyn Connector>, String> {
    let now = now_utc_rfc3339().map_err(|e| e.to_string())?;
    match spec.source_kind.as_str() {
        "manual_import" => {
            let file_name = spec
                .import_file_name
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("import.csv");
            let content = spec
                .import_content
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    "Manual import requires a non-empty CSV or JSON payload.".to_string()
                })?;

            let summary = validate_import_bytes(file_name, content.as_bytes())
                .map_err(|e| e.to_string())?;

            let connector = if summary.format == "json" {
                ManualImportConnector::from_json(content, 50, &now).map_err(|e| e.to_string())?
            } else {
                ManualImportConnector::from_csv(content, 50, &now).map_err(|e| e.to_string())?
            };
            Ok(Arc::new(connector))
        }
        "synthetic_demo" => {
            let mock = SyntheticMockConnector::new(RateBudgetPolicy {
                max_requests_per_window: 1000,
                window_seconds: 1,
                base_backoff_ms: 0,
                max_backoff_ms: 0,
                max_retries: 0,
            });
            let root_key = spec.root_account.canonical_key.clone();
            let plat = spec.root_account.platform.clone();

            mock.set_response(
                &root_key,
                None,
                Ok(ConnectorPage {
                    neighbors: vec![
                        DiscoveredNeighbor {
                            platform: plat.clone(),
                            platform_account_id: Some("synth-101".to_string()),
                            primary_handle: Some("synth_hop1_alpha".to_string()),
                            display_name: Some("Synthetic Hop 1 Alpha".to_string()),
                            relationship_type: "follows".to_string(),
                            direction: RelationshipDirection::Directed,
                        },
                        DiscoveredNeighbor {
                            platform: plat.clone(),
                            platform_account_id: Some("synth-102".to_string()),
                            primary_handle: Some("synth_hop1_beta".to_string()),
                            display_name: Some("Synthetic Hop 1 Beta".to_string()),
                            relationship_type: "follows".to_string(),
                            direction: RelationshipDirection::Directed,
                        },
                    ],
                    next_cursor: None,
                    authorization_scope: "synthetic:read".to_string(),
                    completeness: ScanCompleteness::Complete,
                    observed_at: now.clone(),
                    provenance_source: "synthetic_mock".to_string(),
                }),
            );

            mock.set_response(
                &format!("{plat}:id:synth-101"),
                None,
                Ok(ConnectorPage {
                    neighbors: vec![DiscoveredNeighbor {
                        platform: plat,
                        platform_account_id: Some("synth-201".to_string()),
                        primary_handle: Some("synth_hop2_gamma".to_string()),
                        display_name: Some("Synthetic Hop 2 Gamma".to_string()),
                        relationship_type: "follows".to_string(),
                        direction: RelationshipDirection::Directed,
                    }],
                    next_cursor: None,
                    authorization_scope: "synthetic:read".to_string(),
                    completeness: ScanCompleteness::Complete,
                    observed_at: now,
                    provenance_source: "synthetic_mock".to_string(),
                }),
            );

            Ok(Arc::new(mock))
        }
        other => Err(format!(
            "Unsupported discovery source '{other}'. Use manual_import or synthetic_demo."
        )),
    }
}
