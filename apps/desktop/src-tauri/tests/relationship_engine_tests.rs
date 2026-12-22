use std::collections::HashMap;
use std::sync::Mutex;

use desktop_lib::domain::*;
use desktop_lib::infrastructure::database::Database;
use tempfile::TempDir;

struct SyntheticGraphSource {
    source_name: String,
    // Map: (account_key, cursor) -> NeighborPageResult
    pages: Mutex<HashMap<(String, Option<String>), NeighborPageResult>>,
    // Optional callback count to simulate pause/cancel during traversal
    calls: Mutex<usize>,
    pause_after_calls: Option<(usize, DiscoveryControl)>,
    cancel_after_calls: Option<(usize, DiscoveryControl)>,
}

impl SyntheticGraphSource {
    fn new(source_name: &str) -> Self {
        Self {
            source_name: source_name.to_string(),
            pages: Mutex::new(HashMap::new()),
            calls: Mutex::new(0),
            pause_after_calls: None,
            cancel_after_calls: None,
        }
    }

    fn set_page(
        &self,
        account_key: &str,
        cursor: Option<&str>,
        result: NeighborPageResult,
    ) {
        self.pages.lock().unwrap().insert(
            (account_key.to_string(), cursor.map(str::to_string)),
            result,
        );
    }

    fn call_count(&self) -> usize {
        *self.calls.lock().unwrap()
    }
}

impl DiscoverySource for SyntheticGraphSource {
    fn source_id(&self) -> &str {
        &self.source_name
    }

    fn fetch_neighbors(
        &self,
        account: &Account,
        _requested_fields: &[String],
        cursor: Option<&str>,
    ) -> NeighborPageResult {
        let mut calls = self.calls.lock().unwrap();
        *calls += 1;
        let current_call = *calls;
        drop(calls);

        if let Some((limit, ref ctrl)) = self.pause_after_calls
            && current_call >= limit
        {
            ctrl.pause();
        }
        if let Some((limit, ref ctrl)) = self.cancel_after_calls
            && current_call >= limit
        {
            ctrl.cancel();
        }

        let guard = self.pages.lock().unwrap();
        guard
            .get(&(account.canonical_key.clone(), cursor.map(str::to_string)))
            .cloned()
            .unwrap_or_else(|| {
                NeighborPageResult::Page(NeighborPage {
                    neighbors: Vec::new(),
                    next_cursor: None,
                    authorization_scope: "public_profile".to_string(),
                    completeness: ScanCompleteness::Complete,
                })
            })
    }
}

fn neighbor(id: &str, handle: &str) -> DiscoveredNeighbor {
    DiscoveredNeighbor {
        platform: "instagram".to_string(),
        platform_account_id: Some(id.to_string()),
        primary_handle: Some(handle.to_string()),
        display_name: Some(format!("User {id}")),
        relationship_type: "follows".to_string(),
        direction: RelationshipDirection::Directed,
    }
}

fn complete_page(neighbors: Vec<DiscoveredNeighbor>, next_cursor: Option<&str>) -> NeighborPageResult {
    NeighborPageResult::Page(NeighborPage {
        neighbors,
        next_cursor: next_cursor.map(str::to_string),
        authorization_scope: "public_profile".to_string(),
        completeness: ScanCompleteness::Complete,
    })
}

fn setup_investigation_and_root(db: &Database, root_pid: &str, root_handle: &str) -> (String, Account) {
    let now = "2026-12-20T10:00:00Z".to_string();
    let inv_id = new_id();
    db.create_investigation(&Investigation {
        id: inv_id.clone(),
        title: "Phase 3 Test".to_string(),
        description: None,
        status: InvestigationStatus::Active,
        retention_days: None,
        created_at: now.clone(),
        updated_at: now.clone(),
    })
    .unwrap();

    let root = db
        .upsert_account(&Account {
            id: new_id(),
            platform: "instagram".to_string(),
            platform_account_id: Some(root_pid.to_string()),
            canonical_key: canonical_account_key("instagram", Some(root_pid), Some(root_handle))
                .unwrap(),
            primary_handle: Some(root_handle.to_string()),
            display_name: Some(format!("Root {root_pid}")),
            created_at: now.clone(),
            updated_at: now,
        })
        .unwrap();

    (inv_id, root)
}

#[test]
fn bfs_line_and_branching_tree_records_exact_depths() {
    let db = Database::open_in_memory().unwrap();
    let clock = FixedClock::new("2026-12-20T10:00:00Z");
    let (inv_id, root) = setup_investigation_and_root(&db, "A", "user_a");

    let source = SyntheticGraphSource::new("mock");
    // A -> B, C ; B -> D ; C -> E ; D -> F (depth 3, excluded when max_depth = 2)
    source.set_page(
        "instagram:id:A",
        None,
        complete_page(vec![neighbor("B", "user_b"), neighbor("C", "user_c")], None),
    );
    source.set_page("instagram:id:B", None, complete_page(vec![neighbor("D", "user_d")], None));
    source.set_page("instagram:id:C", None, complete_page(vec![neighbor("E", "user_e")], None));
    source.set_page("instagram:id:D", None, complete_page(vec![neighbor("F", "user_f")], None));

    let engine = DiscoveryEngine::new(&db, &clock);
    let mut events = Vec::new();
    let summary = engine
        .start_run(
            &DiscoveryConfig {
                investigation_id: inv_id,
                root_account_id: root.id,
                mode: ExplorationMode::FullRecheck,
                requested_fields: vec!["follows".to_string()],
                budgets: DiscoveryBudgets {
                    max_depth: 2,
                    ..Default::default()
                },
                freshness_max_age_seconds: 3600,
            },
            &source,
            &DiscoveryControl::new(),
            &mut |ev| events.push(ev),
        )
        .unwrap();

    assert_eq!(summary.status, ExplorationRunStatus::Completed);
    assert_eq!(summary.stop_reason, StopReason::Completed);
    assert_eq!(summary.accounts_discovered, 5); // A, B, C, D, E (F is depth 3)
    assert_eq!(summary.relationships_discovered, 4);
    assert_eq!(summary.max_depth_reached, 2);
    assert!(!events.is_empty());

    let members = db.list_run_members(&summary.run_id).unwrap();
    let depths: HashMap<String, i64> = members
        .into_iter()
        .filter(|m| m.entity_type == RunMemberEntityType::Account)
        .map(|m| {
            let acc = db.get_account(&m.entity_id).unwrap().unwrap();
            (acc.platform_account_id.unwrap(), m.discovered_depth)
        })
        .collect();

    assert_eq!(depths.get("A"), Some(&0));
    assert_eq!(depths.get("B"), Some(&1));
    assert_eq!(depths.get("C"), Some(&1));
    assert_eq!(depths.get("D"), Some(&2));
    assert_eq!(depths.get("E"), Some(&2));
    assert!(!depths.contains_key("F"));
}

#[test]
fn cycles_self_loops_duplicate_edges_and_diamond_paths_deduplicate() {
    let db = Database::open_in_memory().unwrap();
    let clock = FixedClock::new("2026-12-20T10:00:00Z");
    let (inv_id, root) = setup_investigation_and_root(&db, "A", "user_a");

    let source = SyntheticGraphSource::new("mock");
    // Diamond + self-loop + cycle + duplicate edge:
    // A -> A (self-loop), B, C, B (duplicate)
    // B -> D, A (cycle back to root)
    // C -> D (converging path)
    source.set_page(
        "instagram:id:A",
        None,
        complete_page(
            vec![
                neighbor("A", "user_a"),
                neighbor("B", "user_b"),
                neighbor("C", "user_c"),
                neighbor("B", "user_b"),
            ],
            None,
        ),
    );
    source.set_page(
        "instagram:id:B",
        None,
        complete_page(vec![neighbor("D", "user_d"), neighbor("A", "user_a")], None),
    );
    source.set_page("instagram:id:C", None, complete_page(vec![neighbor("D", "user_d")], None));

    let engine = DiscoveryEngine::new(&db, &clock);
    let summary = engine
        .start_run(
            &DiscoveryConfig {
                investigation_id: inv_id,
                root_account_id: root.id,
                mode: ExplorationMode::FullRecheck,
                requested_fields: vec![],
                budgets: DiscoveryBudgets {
                    max_depth: 5,
                    ..Default::default()
                },
                freshness_max_age_seconds: 3600,
            },
            &source,
            &DiscoveryControl::new(),
            &mut |_| {},
        )
        .unwrap();

    assert_eq!(summary.status, ExplorationRunStatus::Completed);
    assert_eq!(summary.accounts_discovered, 4); // A, B, C, D
    // Unique edges: A->A, A->B, A->C, B->D, B->A, C->D = 6
    assert_eq!(summary.relationships_discovered, 6);
    // Requests: A, B, C, D (4 nodes visited once each)
    assert_eq!(summary.requests_used, 4);
}

#[test]
fn multi_root_saved_layers_share_canonical_store_without_erasing_prior_runs() {
    let db = Database::open_in_memory().unwrap();
    let clock = FixedClock::new("2026-12-20T10:00:00Z");
    let (inv_id, root_a) = setup_investigation_and_root(&db, "A", "user_a");

    let source = SyntheticGraphSource::new("mock");
    source.set_page("instagram:id:A", None, complete_page(vec![neighbor("B", "user_b")], None));
    source.set_page("instagram:id:B", None, complete_page(vec![neighbor("E", "user_e")], None));
    source.set_page("instagram:id:E", None, complete_page(vec![neighbor("F", "user_f")], None));

    let engine = DiscoveryEngine::new(&db, &clock);
    let run_a = engine
        .start_run(
            &DiscoveryConfig {
                investigation_id: inv_id.clone(),
                root_account_id: root_a.id,
                mode: ExplorationMode::FullRecheck,
                requested_fields: vec![],
                budgets: DiscoveryBudgets {
                    max_depth: 1,
                    ..Default::default()
                },
                freshness_max_age_seconds: 3600,
            },
            &source,
            &DiscoveryControl::new(),
            &mut |_| {},
        )
        .unwrap();

    let acc_b = db
        .get_account_by_canonical_key("instagram:id:B")
        .unwrap()
        .unwrap();

    let run_b1 = engine
        .start_run(
            &DiscoveryConfig {
                investigation_id: inv_id.clone(),
                root_account_id: acc_b.id.clone(),
                mode: ExplorationMode::FullRecheck,
                requested_fields: vec![],
                budgets: DiscoveryBudgets {
                    max_depth: 1,
                    ..Default::default()
                },
                freshness_max_age_seconds: 3600,
            },
            &source,
            &DiscoveryControl::new(),
            &mut |_| {},
        )
        .unwrap();

    let run_b2 = engine
        .start_run(
            &DiscoveryConfig {
                investigation_id: inv_id,
                root_account_id: acc_b.id,
                mode: ExplorationMode::FullRecheck,
                requested_fields: vec![],
                budgets: DiscoveryBudgets {
                    max_depth: 2,
                    ..Default::default()
                },
                freshness_max_age_seconds: 3600,
            },
            &source,
            &DiscoveryControl::new(),
            &mut |_| {},
        )
        .unwrap();

    assert_eq!(run_a.accounts_discovered, 2); // A, B
    assert_eq!(run_b1.accounts_discovered, 2); // B, E
    assert_eq!(run_b2.accounts_discovered, 3); // B, E, F
    // Prior runs remain intact
    assert_eq!(db.list_run_members(&run_a.run_id).unwrap().len(), 3); // 2 accounts + 1 rel
    assert_eq!(db.list_run_members(&run_b1.run_id).unwrap().len(), 3);
}

#[test]
fn budgets_enforce_max_accounts_max_edges_and_max_requests() {
    let db = Database::open_in_memory().unwrap();
    let clock = FixedClock::new("2026-12-20T10:00:00Z");
    let (inv_id, root) = setup_investigation_and_root(&db, "A", "user_a");

    let source = SyntheticGraphSource::new("mock");
    source.set_page(
        "instagram:id:A",
        None,
        complete_page(
            vec![
                neighbor("B", "b"),
                neighbor("C", "c"),
                neighbor("D", "d"),
                neighbor("E", "e"),
            ],
            None,
        ),
    );

    let engine = DiscoveryEngine::new(&db, &clock);

    // max_accounts = 3 (A + B + C)
    let sum_acc = engine
        .start_run(
            &DiscoveryConfig {
                investigation_id: inv_id.clone(),
                root_account_id: root.id.clone(),
                mode: ExplorationMode::FullRecheck,
                requested_fields: vec![],
                budgets: DiscoveryBudgets {
                    max_depth: 2,
                    max_accounts: 3,
                    ..Default::default()
                },
                freshness_max_age_seconds: 3600,
            },
            &source,
            &DiscoveryControl::new(),
            &mut |_| {},
        )
        .unwrap();
    assert_eq!(sum_acc.stop_reason, StopReason::MaxAccountsReached);
    assert_eq!(sum_acc.accounts_discovered, 3);

    // max_edges = 2
    let sum_edge = engine
        .start_run(
            &DiscoveryConfig {
                investigation_id: inv_id.clone(),
                root_account_id: root.id.clone(),
                mode: ExplorationMode::FullRecheck,
                requested_fields: vec![],
                budgets: DiscoveryBudgets {
                    max_depth: 2,
                    max_edges: 2,
                    ..Default::default()
                },
                freshness_max_age_seconds: 3600,
            },
            &source,
            &DiscoveryControl::new(),
            &mut |_| {},
        )
        .unwrap();
    assert_eq!(sum_edge.stop_reason, StopReason::MaxEdgesReached);
    assert_eq!(sum_edge.relationships_discovered, 2);

    // max_requests = 1
    let sum_req = engine
        .start_run(
            &DiscoveryConfig {
                investigation_id: inv_id,
                root_account_id: root.id,
                mode: ExplorationMode::FullRecheck,
                requested_fields: vec![],
                budgets: DiscoveryBudgets {
                    max_depth: 2,
                    max_requests: 1,
                    ..Default::default()
                },
                freshness_max_age_seconds: 3600,
            },
            &source,
            &DiscoveryControl::new(),
            &mut |_| {},
        )
        .unwrap();
    assert_eq!(sum_req.stop_reason, StopReason::MaxRequestsReached);
    assert_eq!(sum_req.requests_used, 1);
}

#[test]
fn complete_scan_absence_vs_partial_and_not_authorized_semantics() {
    let db = Database::open_in_memory().unwrap();
    let clock = FixedClock::new("2026-12-20T10:00:00Z");
    let (inv_id, root) = setup_investigation_and_root(&db, "A", "user_a");

    let source = SyntheticGraphSource::new("mock");
    source.set_page(
        "instagram:id:A",
        None,
        complete_page(vec![neighbor("B", "b"), neighbor("C", "c")], None),
    );

    let engine = DiscoveryEngine::new(&db, &clock);
    engine
        .start_run(
            &DiscoveryConfig {
                investigation_id: inv_id.clone(),
                root_account_id: root.id.clone(),
                mode: ExplorationMode::FullRecheck,
                requested_fields: vec![],
                budgets: DiscoveryBudgets {
                    max_depth: 1,
                    ..Default::default()
                },
                freshness_max_age_seconds: 3600,
            },
            &source,
            &DiscoveryControl::new(),
            &mut |_| {},
        )
        .unwrap();

    let rel_ac = db
        .get_relationship_by_canonical_key(&canonical_relationship_key(
            &root.id,
            &db.get_account_by_canonical_key("instagram:id:C")
                .unwrap()
                .unwrap()
                .id,
            "follows",
            RelationshipDirection::Directed,
        )
        .unwrap())
        .unwrap()
        .unwrap();

    // 1) Partial scan where C is missing must NOT record ObservedAbsentCompleteScan
    clock.set("2026-12-20T11:00:00Z");
    source.set_page(
        "instagram:id:A",
        None,
        NeighborPageResult::Page(NeighborPage {
            neighbors: vec![neighbor("B", "b")],
            next_cursor: None,
            authorization_scope: "public_profile".to_string(),
            completeness: ScanCompleteness::Partial,
        }),
    );
    let partial_sum = engine
        .start_run(
            &DiscoveryConfig {
                investigation_id: inv_id.clone(),
                root_account_id: root.id.clone(),
                mode: ExplorationMode::FullRecheck,
                requested_fields: vec![],
                budgets: DiscoveryBudgets {
                    max_depth: 1,
                    ..Default::default()
                },
                freshness_max_age_seconds: 3600,
            },
            &source,
            &DiscoveryControl::new(),
            &mut |_| {},
        )
        .unwrap();
    assert_eq!(partial_sum.absent_in_complete_scan, 0);

    // 2) NotAuthorized must NOT record ObservedAbsentCompleteScan
    clock.set("2026-12-20T11:30:00Z");
    source.set_page(
        "instagram:id:A",
        None,
        NeighborPageResult::NotAuthorized {
            authorization_scope: "follows".to_string(),
            reason: "scope_denied",
        },
    );
    let auth_sum = engine
        .start_run(
            &DiscoveryConfig {
                investigation_id: inv_id.clone(),
                root_account_id: root.id.clone(),
                mode: ExplorationMode::FullRecheck,
                requested_fields: vec![],
                budgets: DiscoveryBudgets {
                    max_depth: 1,
                    ..Default::default()
                },
                freshness_max_age_seconds: 3600,
            },
            &source,
            &DiscoveryControl::new(),
            &mut |_| {},
        )
        .unwrap();
    assert_eq!(auth_sum.absent_in_complete_scan, 0);
    assert_eq!(auth_sum.inaccessible_or_unknown, 1);

    // 3) Complete scan where C is absent MUST record ObservedAbsentCompleteScan while preserving last_seen_at
    clock.set("2026-12-20T12:00:00Z");
    source.set_page("instagram:id:A", None, complete_page(vec![neighbor("B", "b")], None));
    let complete_sum = engine
        .start_run(
            &DiscoveryConfig {
                investigation_id: inv_id,
                root_account_id: root.id,
                mode: ExplorationMode::FullRecheck,
                requested_fields: vec![],
                budgets: DiscoveryBudgets {
                    max_depth: 1,
                    ..Default::default()
                },
                freshness_max_age_seconds: 3600,
            },
            &source,
            &DiscoveryControl::new(),
            &mut |_| {},
        )
        .unwrap();
    assert_eq!(complete_sum.absent_in_complete_scan, 1);

    let updated_rel_ac = db
        .get_relationship_by_canonical_key(&rel_ac.canonical_key)
        .unwrap()
        .unwrap();
    assert_eq!(
        updated_rel_ac.last_seen_at.as_deref(),
        Some("2026-12-20T10:00:00Z")
    );
    assert_eq!(
        updated_rel_ac.last_checked_at.as_deref(),
        Some("2026-12-20T12:00:00Z")
    );

    let obs = db.list_relationship_observations(&rel_ac.id).unwrap();
    assert_eq!(obs[0].observation_state, ObservationState::ObservedAbsentCompleteScan);
    assert_eq!(obs[1].observation_state, ObservationState::ObservedPresent);
}

#[test]
fn instant_refresh_and_full_recheck_modes_use_freshness_policy() {
    let db = Database::open_in_memory().unwrap();
    let clock = FixedClock::new("2026-12-20T10:00:00Z");
    let (inv_id, root) = setup_investigation_and_root(&db, "A", "user_a");

    let source = SyntheticGraphSource::new("mock");
    source.set_page("instagram:id:A", None, complete_page(vec![neighbor("B", "b")], None));

    let engine = DiscoveryEngine::new(&db, &clock);
    // Initial full check at 10:00:00Z
    engine
        .start_run(
            &DiscoveryConfig {
                investigation_id: inv_id.clone(),
                root_account_id: root.id.clone(),
                mode: ExplorationMode::FullRecheck,
                requested_fields: vec![],
                budgets: DiscoveryBudgets {
                    max_depth: 1,
                    ..Default::default()
                },
                freshness_max_age_seconds: 600,
            },
            &source,
            &DiscoveryControl::new(),
            &mut |_| {},
        )
        .unwrap();
    assert_eq!(source.call_count(), 1);

    // At 10:05:00Z (300s < 600s), Refresh reuses cache (0 new source calls)
    clock.set("2026-12-20T10:05:00Z");
    let refresh_fresh = engine
        .start_run(
            &DiscoveryConfig {
                investigation_id: inv_id.clone(),
                root_account_id: root.id.clone(),
                mode: ExplorationMode::Refresh,
                requested_fields: vec![],
                budgets: DiscoveryBudgets {
                    max_depth: 1,
                    ..Default::default()
                },
                freshness_max_age_seconds: 600,
            },
            &source,
            &DiscoveryControl::new(),
            &mut |_| {},
        )
        .unwrap();
    assert_eq!(refresh_fresh.cached_reused, 1);
    assert_eq!(source.call_count(), 1);

    // At 10:20:00Z (1200s > 600s), Instant STILL uses 0 source calls
    clock.set("2026-12-20T10:20:00Z");
    let instant_stale = engine
        .start_run(
            &DiscoveryConfig {
                investigation_id: inv_id.clone(),
                root_account_id: root.id.clone(),
                mode: ExplorationMode::Instant,
                requested_fields: vec![],
                budgets: DiscoveryBudgets {
                    max_depth: 1,
                    ..Default::default()
                },
                freshness_max_age_seconds: 600,
            },
            &source,
            &DiscoveryControl::new(),
            &mut |_| {},
        )
        .unwrap();
    assert_eq!(instant_stale.cached_reused, 1);
    assert_eq!(source.call_count(), 1);

    // At 10:20:00Z, Refresh detects stale cache and calls source
    let refresh_stale = engine
        .start_run(
            &DiscoveryConfig {
                investigation_id: inv_id,
                root_account_id: root.id,
                mode: ExplorationMode::Refresh,
                requested_fields: vec![],
                budgets: DiscoveryBudgets {
                    max_depth: 1,
                    ..Default::default()
                },
                freshness_max_age_seconds: 600,
            },
            &source,
            &DiscoveryControl::new(),
            &mut |_| {},
        )
        .unwrap();
    assert_eq!(refresh_stale.stale_refreshed, 1);
    assert_eq!(source.call_count(), 2);
}

#[test]
fn restart_recovery_reclaims_running_jobs_without_duplicating_members() {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("restart_recovery.sqlite");
    let clock = FixedClock::new("2026-12-20T10:00:00Z");

    let run_id = new_id();
    let inv_id: String;
    let root_id: String;
    let b_id: String;

    {
        let db = Database::open(&db_path).unwrap();
        let (inv, root) = setup_investigation_and_root(&db, "A", "a");
        inv_id = inv;
        root_id = root.id.clone();

        let b = db
            .upsert_account(&Account {
                id: new_id(),
                platform: "instagram".to_string(),
                platform_account_id: Some("B".to_string()),
                canonical_key: "instagram:id:B".to_string(),
                primary_handle: Some("b".to_string()),
                display_name: None,
                created_at: "2026-12-20T10:00:00Z".to_string(),
                updated_at: "2026-12-20T10:00:00Z".to_string(),
            })
            .unwrap();
        b_id = b.id.clone();

        db.create_run(&ExplorationRun {
            id: run_id.clone(),
            investigation_id: inv_id,
            root_account_id: root_id.clone(),
            mode: ExplorationMode::FullRecheck,
            max_depth: 2,
            max_accounts: 100,
            max_edges: 200,
            requested_fields_json: "[]".to_string(),
            budgets_json: serde_json::to_string(&DiscoveryBudgets {
                max_depth: 2,
                ..Default::default()
            })
            .unwrap(),
            status: ExplorationRunStatus::Running,
            started_at: Some("2026-12-20T10:00:00Z".to_string()),
            ended_at: None,
            created_at: "2026-12-20T10:00:00Z".to_string(),
        })
        .unwrap();

        db.add_run_member(&ExplorationRunMember {
            id: new_id(),
            run_id: run_id.clone(),
            entity_type: RunMemberEntityType::Account,
            entity_id: root_id,
            discovered_depth: 0,
            inclusion_reason: "root".to_string(),
            created_at: "2026-12-20T10:00:00Z".to_string(),
        })
        .unwrap();
        db.add_run_member(&ExplorationRunMember {
            id: new_id(),
            run_id: run_id.clone(),
            entity_type: RunMemberEntityType::Account,
            entity_id: b_id.clone(),
            discovered_depth: 1,
            inclusion_reason: "follows".to_string(),
            created_at: "2026-12-20T10:00:00Z".to_string(),
        })
        .unwrap();

        // Simulate crash mid-job: job for B is stuck in `running`
        db.enqueue_job(&CollectionJob {
            id: new_id(),
            run_id: run_id.clone(),
            idempotency_key: format!("{run_id}:expand:{b_id}:d1"),
            job_type: "expand_account".to_string(),
            payload_json: format!(r#"{{"accountId":"{b_id}","depth":1,"cursor":null}}"#),
            state: CollectionJobState::Running,
            attempt_count: 0,
            max_attempts: 3,
            next_eligible_at: "2026-12-20T10:00:00Z".to_string(),
            last_error_code: None,
            created_at: "2026-12-20T10:00:00Z".to_string(),
            updated_at: "2026-12-20T10:00:00Z".to_string(),
        })
        .unwrap();
    }

    // Reopen DB after simulated restart
    let db = Database::open(&db_path).unwrap();
    let source = SyntheticGraphSource::new("mock");
    source.set_page("instagram:id:B", None, complete_page(vec![neighbor("C", "c")], None));

    let engine = DiscoveryEngine::new(&db, &clock);
    let summary = engine
        .resume_run(&run_id, 3600, &source, &DiscoveryControl::new(), &mut |_| {})
        .unwrap();

    assert_eq!(summary.status, ExplorationRunStatus::Completed);
    assert_eq!(summary.accounts_discovered, 3); // A, B, C (no duplicates)
    assert_eq!(summary.relationships_discovered, 1); // B->C
}

#[test]
fn pause_resume_and_cancel_controls_stop_cleanly() {
    let db = Database::open_in_memory().unwrap();
    let clock = FixedClock::new("2026-12-20T10:00:00Z");
    let (inv_id, root) = setup_investigation_and_root(&db, "A", "a");

    let ctrl_pause = DiscoveryControl::new();
    let mut source_pause = SyntheticGraphSource::new("mock");
    source_pause.pause_after_calls = Some((1, ctrl_pause.clone()));
    source_pause.set_page("instagram:id:A", None, complete_page(vec![neighbor("B", "b")], None));
    source_pause.set_page("instagram:id:B", None, complete_page(vec![neighbor("C", "c")], None));

    let engine = DiscoveryEngine::new(&db, &clock);
    let paused = engine
        .start_run(
            &DiscoveryConfig {
                investigation_id: inv_id.clone(),
                root_account_id: root.id.clone(),
                mode: ExplorationMode::FullRecheck,
                requested_fields: vec![],
                budgets: DiscoveryBudgets {
                    max_depth: 2,
                    ..Default::default()
                },
                freshness_max_age_seconds: 3600,
            },
            &source_pause,
            &ctrl_pause,
            &mut |_| {},
        )
        .unwrap();

    assert_eq!(paused.status, ExplorationRunStatus::Paused);
    assert_eq!(paused.stop_reason, StopReason::Paused);
    assert_eq!(paused.accounts_discovered, 2); // A, B (C not yet expanded)

    // Resume and finish
    ctrl_pause.resume();
    source_pause.pause_after_calls = None;
    let resumed = engine
        .resume_run(&paused.run_id, 3600, &source_pause, &ctrl_pause, &mut |_| {})
        .unwrap();
    assert_eq!(resumed.status, ExplorationRunStatus::Completed);
    assert_eq!(resumed.accounts_discovered, 3); // A, B, C

    // Cancel test
    let ctrl_cancel = DiscoveryControl::new();
    ctrl_cancel.cancel();
    let cancelled = engine
        .start_run(
            &DiscoveryConfig {
                investigation_id: inv_id,
                root_account_id: root.id,
                mode: ExplorationMode::FullRecheck,
                requested_fields: vec![],
                budgets: DiscoveryBudgets::default(),
                freshness_max_age_seconds: 3600,
            },
            &source_pause,
            &ctrl_cancel,
            &mut |_| {},
        )
        .unwrap();
    assert_eq!(cancelled.status, ExplorationRunStatus::Cancelled);
    assert_eq!(cancelled.stop_reason, StopReason::Cancelled);
}

#[test]
fn paginated_reordered_duplicates_and_similar_usernames_stay_distinct() {
    let db = Database::open_in_memory().unwrap();
    let clock = FixedClock::new("2026-12-20T10:00:00Z");
    let (inv_id, root) = setup_investigation_and_root(&db, "A", "a");

    let source = SyntheticGraphSource::new("mock");
    // Page 1 has @alex_dev (id 101) and @alex.dev (id 102)
    source.set_page(
        "instagram:id:A",
        None,
        complete_page(
            vec![
                neighbor("101", "alex_dev"),
                neighbor("102", "alex.dev"),
            ],
            Some("p2"),
        ),
    );
    // Page 2 has duplicate of @alex_dev in different order
    source.set_page(
        "instagram:id:A",
        Some("p2"),
        complete_page(vec![neighbor("101", "alex_dev")], None),
    );

    let engine = DiscoveryEngine::new(&db, &clock);
    let summary = engine
        .start_run(
            &DiscoveryConfig {
                investigation_id: inv_id,
                root_account_id: root.id,
                mode: ExplorationMode::FullRecheck,
                requested_fields: vec![],
                budgets: DiscoveryBudgets {
                    max_depth: 1,
                    ..Default::default()
                },
                freshness_max_age_seconds: 3600,
            },
            &source,
            &DiscoveryControl::new(),
            &mut |_| {},
        )
        .unwrap();

    assert_eq!(summary.accounts_discovered, 3); // A, 101, 102
    assert_eq!(summary.relationships_discovered, 2);
    assert_eq!(summary.requests_used, 2);

    let a101 = db
        .get_account_by_canonical_key("instagram:id:101")
        .unwrap()
        .unwrap();
    let a102 = db
        .get_account_by_canonical_key("instagram:id:102")
        .unwrap()
        .unwrap();
    assert_ne!(a101.id, a102.id);
}
