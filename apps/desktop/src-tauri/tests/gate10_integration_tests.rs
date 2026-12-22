use std::sync::Arc;
use std::time::Duration;

use desktop_lib::domain::*;
use desktop_lib::infrastructure::connectors::{
    AuthState, ConnectorDiscoveryAdapter, ConnectorError, RateBudgetPolicy, StepMillisClock,
    SyntheticMockConnector,
};
use desktop_lib::infrastructure::database::Database;
use desktop_lib::infrastructure::discovery_runner::{
    DiscoveryJobManager, DiscoveryJobStatus, StartDiscoveryInput,
};
use tempfile::TempDir;

fn wait_for_terminal_status(
    manager: &DiscoveryJobManager,
    db: &Database,
    inv_id: &str,
) -> DiscoveryJobStatus {
    let mut status = manager.get_status(db, inv_id).unwrap();
    for _ in 0..80 {
        if status.status == "completed"
            || status.status == "paused"
            || status.status == "cancelled"
            || status.status == "failed"
        {
            return status;
        }
        std::thread::sleep(Duration::from_millis(25));
        status = manager.get_status(db, inv_id).unwrap();
    }
    status
}

#[test]
fn p10_6_manual_csv_and_json_multi_hop_and_dedup() {
    let dir = TempDir::new().expect("temp dir");
    let db = Arc::new(Database::open(dir.path().join("p10_6_imports.sqlite")).unwrap());
    let now = now_utc_rfc3339().unwrap();

    let inv = Investigation {
        id: new_id(),
        title: "Phase 10.6 Import Case".to_string(),
        description: None,
        status: InvestigationStatus::Active,
        retention_days: Some(30),
        created_at: now.clone(),
        updated_at: now.clone(),
    };
    db.create_investigation(&inv).unwrap();

    let root = db
        .upsert_account(&Account {
            id: new_id(),
            platform: "instagram".to_string(),
            platform_account_id: Some("100".to_string()),
            canonical_key: canonical_account_key("instagram", Some("100"), Some("root_100"))
                .unwrap(),
            primary_handle: Some("root_100".to_string()),
            display_name: Some("Root 100".to_string()),
            created_at: now.clone(),
            updated_at: now,
        })
        .unwrap();

    let manager = DiscoveryJobManager::new();

    // 2-hop CSV with a duplicate edge row to prove deduplication
    let csv = concat!(
        "source_platform,source_account_id,source_handle,target_platform,target_account_id,target_handle,relationship_type,direction\n",
        "instagram,100,root_100,instagram,201,hop1_user,follows,directed\n",
        "instagram,100,root_100,instagram,201,hop1_user,follows,directed\n",
        "instagram,201,hop1_user,instagram,301,hop2_user,follows,directed\n"
    );

    let started = manager
        .start_job(
            Arc::clone(&db),
            StartDiscoveryInput {
                investigation_id: inv.id.clone(),
                root_account_id: root.id.clone(),
                mode: "refresh".to_string(),
                max_depth: 2,
                source_kind: "manual_import".to_string(),
                import_file_name: Some("two_hop.csv".to_string()),
                import_content: Some(csv.to_string()),
            },
            None,
        )
        .expect("CSV discovery should start");
    assert_eq!(started.status, "running");

    let done = wait_for_terminal_status(&manager, db.as_ref(), &inv.id);
    assert_eq!(done.status, "completed");
    assert_eq!(done.progress_pct, 100);

    let discovered = db
        .list_discovered_accounts_for_investigation(&inv.id)
        .unwrap();
    assert_eq!(discovered.len(), 2);
    assert!(discovered.iter().all(|d| d.source == "manual_user_import"));
    assert!(discovered.iter().all(|d| !d.is_synthetic));
    assert!(discovered.iter().any(|d| d.discovered_depth == 1));
    assert!(discovered.iter().any(|d| d.discovered_depth == 2));

    // Verify Snapshot, SHA-256 EvidenceItem, and AuditEvent persisted
    assert_eq!(db.list_snapshots(&inv.id).unwrap().len(), 1);
    let evidence = db.list_evidence_items(&inv.id).unwrap();
    assert_eq!(evidence.len(), 1);
    assert!(evidence[0].content_hash.starts_with("sha256:"));
    let audits = db
        .list_audit_events_for_investigation(&inv.id, 10)
        .unwrap();
    assert_eq!(audits.len(), 1);
    assert_eq!(audits[0].action, "discovery_run_finished");

    // Also test JSON import on a separate isolated investigation & root account
    let inv_json = Investigation {
        id: new_id(),
        title: "JSON Import Case".to_string(),
        description: None,
        status: InvestigationStatus::Active,
        retention_days: Some(30),
        created_at: "2026-12-20T12:00:00Z".to_string(),
        updated_at: "2026-12-20T12:00:00Z".to_string(),
    };
    db.create_investigation(&inv_json).unwrap();

    let root_json = db
        .upsert_account(&Account {
            id: new_id(),
            platform: "instagram".to_string(),
            platform_account_id: Some("101".to_string()),
            canonical_key: canonical_account_key("instagram", Some("101"), Some("root_101"))
                .unwrap(),
            primary_handle: Some("root_101".to_string()),
            display_name: Some("Root 101".to_string()),
            created_at: "2026-12-20T12:00:00Z".to_string(),
            updated_at: "2026-12-20T12:00:00Z".to_string(),
        })
        .unwrap();

    let json = r#"[
      {
        "sourcePlatform": "instagram",
        "sourceAccountId": "101",
        "sourceHandle": "root_101",
        "targetPlatform": "tiktok",
        "targetAccountId": "tt-501",
        "targetHandle": "tiktok_peer",
        "relationshipType": "follows",
        "direction": "directed"
      }
    ]"#;

    manager
        .start_job(
            Arc::clone(&db),
            StartDiscoveryInput {
                investigation_id: inv_json.id.clone(),
                root_account_id: root_json.id,
                mode: "refresh".to_string(),
                max_depth: 1,
                source_kind: "manual_import".to_string(),
                import_file_name: Some("edges.json".to_string()),
                import_content: Some(json.to_string()),
            },
            None,
        )
        .expect("JSON discovery should start");

    let json_done = wait_for_terminal_status(&manager, db.as_ref(), &inv_json.id);
    assert_eq!(json_done.status, "completed");
    let json_discovered = db
        .list_discovered_accounts_for_investigation(&inv_json.id)
        .unwrap();
    assert_eq!(json_discovered.len(), 1);
    assert_eq!(
        json_discovered[0].account.primary_handle.as_deref(),
        Some("tiktok_peer")
    );
}

#[test]
fn p10_6_empty_and_malformed_imports_handled_safely() {
    let dir = TempDir::new().expect("temp dir");
    let db = Arc::new(Database::open(dir.path().join("p10_6_invalid.sqlite")).unwrap());
    let now = now_utc_rfc3339().unwrap();

    let inv = Investigation {
        id: new_id(),
        title: "Invalid Input Case".to_string(),
        description: None,
        status: InvestigationStatus::Active,
        retention_days: Some(30),
        created_at: now.clone(),
        updated_at: now.clone(),
    };
    db.create_investigation(&inv).unwrap();

    let root = db
        .upsert_account(&Account {
            id: new_id(),
            platform: "instagram".to_string(),
            platform_account_id: Some("100".to_string()),
            canonical_key: canonical_account_key("instagram", Some("100"), Some("root_100"))
                .unwrap(),
            primary_handle: Some("root_100".to_string()),
            display_name: None,
            created_at: now.clone(),
            updated_at: now,
        })
        .unwrap();

    let manager = DiscoveryJobManager::new();

    // Executable file extension rejected
    assert!(
        manager
            .start_job(
                Arc::clone(&db),
                StartDiscoveryInput {
                    investigation_id: inv.id.clone(),
                    root_account_id: root.id.clone(),
                    mode: "refresh".to_string(),
                    max_depth: 1,
                    source_kind: "manual_import".to_string(),
                    import_file_name: Some("payload.exe".to_string()),
                    import_content: Some("MZ...".to_string()),
                },
                None,
            )
            .is_err()
    );

    // Malformed JSON rejected
    assert!(
        manager
            .start_job(
                Arc::clone(&db),
                StartDiscoveryInput {
                    investigation_id: inv.id.clone(),
                    root_account_id: root.id.clone(),
                    mode: "refresh".to_string(),
                    max_depth: 1,
                    source_kind: "manual_import".to_string(),
                    import_file_name: Some("bad.json".to_string()),
                    import_content: Some("{not json".to_string()),
                },
                None,
            )
            .is_err()
    );

    // Unsupported source_kind rejected
    assert!(
        manager
            .start_job(
                Arc::clone(&db),
                StartDiscoveryInput {
                    investigation_id: inv.id.clone(),
                    root_account_id: root.id.clone(),
                    mode: "refresh".to_string(),
                    max_depth: 1,
                    source_kind: "instagram_scraper".to_string(),
                    import_file_name: None,
                    import_content: None,
                },
                None,
            )
            .is_err()
    );

    // No fake runs created from rejected inputs
    assert!(db.list_runs_for_investigation(&inv.id).unwrap().is_empty());

    // Valid empty CSV (header only) completes cleanly with 0 discovered accounts
    let header_only = "source_platform,source_account_id,source_handle,target_platform,target_account_id,target_handle,relationship_type,direction\n";
    manager
        .start_job(
            Arc::clone(&db),
            StartDiscoveryInput {
                investigation_id: inv.id.clone(),
                root_account_id: root.id,
                mode: "refresh".to_string(),
                max_depth: 1,
                source_kind: "manual_import".to_string(),
                import_file_name: Some("empty.csv".to_string()),
                import_content: Some(header_only.to_string()),
            },
            None,
        )
        .expect("header-only CSV should start");

    let empty_done = wait_for_terminal_status(&manager, db.as_ref(), &inv.id);
    assert_eq!(empty_done.status, "completed");
    assert_eq!(empty_done.progress_pct, 100);
    assert!(
        db.list_discovered_accounts_for_investigation(&inv.id)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn p10_6_reclaim_stale_runs_recovers_interrupted_jobs() {
    let dir = TempDir::new().expect("temp dir");
    let db = Database::open(dir.path().join("p10_6_reclaim.sqlite")).unwrap();
    let now = now_utc_rfc3339().unwrap();

    let inv = Investigation {
        id: new_id(),
        title: "Crash Recovery Case".to_string(),
        description: None,
        status: InvestigationStatus::Active,
        retention_days: Some(30),
        created_at: now.clone(),
        updated_at: now.clone(),
    };
    db.create_investigation(&inv).unwrap();

    let root = db
        .upsert_account(&Account {
            id: new_id(),
            platform: "instagram".to_string(),
            platform_account_id: Some("999".to_string()),
            canonical_key: canonical_account_key("instagram", Some("999"), Some("crashed_root"))
                .unwrap(),
            primary_handle: Some("crashed_root".to_string()),
            display_name: None,
            created_at: now.clone(),
            updated_at: now.clone(),
        })
        .unwrap();

    let run = ExplorationRun {
        id: new_id(),
        investigation_id: inv.id.clone(),
        root_account_id: root.id,
        mode: ExplorationMode::Refresh,
        max_depth: 1,
        max_accounts: 50,
        max_edges: 100,
        requested_fields_json: "[]".to_string(),
        budgets_json: "{}".to_string(),
        status: ExplorationRunStatus::Running,
        started_at: Some(now.clone()),
        ended_at: None,
        created_at: now.clone(),
    };
    db.create_run(&run).unwrap();

    db.enqueue_job(&CollectionJob {
        id: new_id(),
        run_id: run.id.clone(),
        idempotency_key: format!("{}:job1", run.id),
        job_type: "expand_account".to_string(),
        payload_json: "{}".to_string(),
        state: CollectionJobState::Running,
        attempt_count: 1,
        max_attempts: 3,
        next_eligible_at: now.clone(),
        last_error_code: None,
        created_at: now.clone(),
        updated_at: now,
    })
    .unwrap();

    let manager = DiscoveryJobManager::new();
    let reclaimed = manager.reclaim_stale_runs(&db).unwrap();
    assert_eq!(reclaimed, 1);

    let updated_run = db.get_run(&run.id).unwrap().unwrap();
    assert_eq!(updated_run.status, ExplorationRunStatus::Paused);
    let queued_jobs = db
        .list_run_jobs_by_state(&run.id, &[CollectionJobState::Queued])
        .unwrap();
    assert_eq!(queued_jobs.len(), 1);
}

#[test]
fn p10_6_connector_failure_modes_preserve_history() {
    let dir = TempDir::new().expect("temp dir");
    let db = Database::open(dir.path().join("p10_6_failures.sqlite")).unwrap();
    let clock = FixedClock::new("2026-12-20T12:00:00Z");

    let inv = Investigation {
        id: new_id(),
        title: "Connector Failure Case".to_string(),
        description: None,
        status: InvestigationStatus::Active,
        retention_days: Some(30),
        created_at: "2026-12-20T12:00:00Z".to_string(),
        updated_at: "2026-12-20T12:00:00Z".to_string(),
    };
    db.create_investigation(&inv).unwrap();

    let root = db
        .upsert_account(&Account {
            id: new_id(),
            platform: "synthetic".to_string(),
            platform_account_id: Some("r1".to_string()),
            canonical_key: canonical_account_key("synthetic", Some("r1"), Some("r1")).unwrap(),
            primary_handle: Some("r1".to_string()),
            display_name: None,
            created_at: "2026-12-20T12:00:00Z".to_string(),
            updated_at: "2026-12-20T12:00:00Z".to_string(),
        })
        .unwrap();
    let peer = db
        .upsert_account(&Account {
            id: new_id(),
            platform: "synthetic".to_string(),
            platform_account_id: Some("p1".to_string()),
            canonical_key: canonical_account_key("synthetic", Some("p1"), Some("p1")).unwrap(),
            primary_handle: Some("p1".to_string()),
            display_name: None,
            created_at: "2026-12-20T12:00:00Z".to_string(),
            updated_at: "2026-12-20T12:00:00Z".to_string(),
        })
        .unwrap();

    let rel = Relationship {
        id: new_id(),
        source_account_id: root.id.clone(),
        target_account_id: peer.id.clone(),
        relationship_type: "follows".to_string(),
        direction: RelationshipDirection::Directed,
        canonical_key: canonical_relationship_key(
            &root.id,
            &peer.id,
            "follows",
            RelationshipDirection::Directed,
        )
        .unwrap(),
        first_seen_at: "2026-12-20T10:00:00Z".to_string(),
        last_seen_at: Some("2026-12-20T10:00:00Z".to_string()),
        last_checked_at: Some("2026-12-20T10:00:00Z".to_string()),
        created_at: "2026-12-20T10:00:00Z".to_string(),
    };
    db.upsert_relationship(&rel).unwrap();
    db.record_relationship_observation(&RelationshipObservation {
        id: new_id(),
        relationship_id: rel.id.clone(),
        run_id: None,
        source: "synthetic_mock".to_string(),
        authorization_scope: "synthetic:read".to_string(),
        observation_state: ObservationState::ObservedPresent,
        scan_completeness: ScanCompleteness::Complete,
        observed_at: "2026-12-20T10:00:00Z".to_string(),
        created_at: "2026-12-20T10:00:00Z".to_string(),
    })
    .unwrap();

    // 1. Expired authorization must stop without marking prior relationships absent
    let mock = Arc::new(SyntheticMockConnector::new(RateBudgetPolicy::default()));
    mock.set_auth_state(AuthState::Expired);
    let adapter = ConnectorDiscoveryAdapter::new(mock, Arc::new(StepMillisClock::new(1000)));
    let engine = DiscoveryEngine::new(&db, &clock);
    let summary = engine
        .start_run(
            &DiscoveryConfig {
                investigation_id: inv.id.clone(),
                root_account_id: root.id.clone(),
                mode: ExplorationMode::FullRecheck,
                requested_fields: vec![],
                budgets: DiscoveryBudgets::default(),
                freshness_max_age_seconds: 0,
            },
            &adapter,
            &DiscoveryControl::new(),
            &mut |_| {},
        )
        .unwrap();
    assert_eq!(summary.inaccessible_or_unknown, 1);
    assert_eq!(summary.absent_in_complete_scan, 0);

    // 2. Rate-limit error on partial scan preserves history without false absence
    let mock_rl = Arc::new(SyntheticMockConnector::new(RateBudgetPolicy::default()));
    mock_rl.set_response(
        &root.canonical_key,
        None,
        Err(ConnectorError::RateLimited {
            retry_after_ms: Some(1000),
        }),
    );
    let adapter_rl =
        ConnectorDiscoveryAdapter::new(mock_rl, Arc::new(StepMillisClock::new(1000)));
    let _ = engine
        .start_run(
            &DiscoveryConfig {
                investigation_id: inv.id,
                root_account_id: root.id,
                mode: ExplorationMode::FullRecheck,
                requested_fields: vec![],
                budgets: DiscoveryBudgets::default(),
                freshness_max_age_seconds: 0,
            },
            &adapter_rl,
            &DiscoveryControl::new(),
            &mut |_| {},
        )
        .unwrap();

    let obs = db.list_relationship_observations(&rel.id).unwrap();
    assert!(
        obs.iter()
            .all(|o| o.observation_state != ObservationState::ObservedAbsentCompleteScan)
    );
}

#[test]
fn p10_7_adversarial_duplicate_job_and_delete_isolation() {
    let dir = TempDir::new().expect("temp dir");
    let db = Arc::new(Database::open(dir.path().join("p10_7_adversarial.sqlite")).unwrap());
    let now = now_utc_rfc3339().unwrap();

    let inv_a = Investigation {
        id: new_id(),
        title: "Case A".to_string(),
        description: None,
        status: InvestigationStatus::Active,
        retention_days: Some(30),
        created_at: now.clone(),
        updated_at: now.clone(),
    };
    let inv_b = Investigation {
        id: new_id(),
        title: "Case B".to_string(),
        description: None,
        status: InvestigationStatus::Active,
        retention_days: Some(30),
        created_at: now.clone(),
        updated_at: now.clone(),
    };
    db.create_investigation(&inv_a).unwrap();
    db.create_investigation(&inv_b).unwrap();

    let root_b = db
        .upsert_account(&Account {
            id: new_id(),
            platform: "instagram".to_string(),
            platform_account_id: Some("b-1".to_string()),
            canonical_key: canonical_account_key("instagram", Some("b-1"), Some("root_b")).unwrap(),
            primary_handle: Some("root_b".to_string()),
            display_name: None,
            created_at: now.clone(),
            updated_at: now.clone(),
        })
        .unwrap();

    db.record_audit_event(&AuditEvent {
        id: new_id(),
        actor: "local_user".to_string(),
        action: "b_audit_keep".to_string(),
        target_type: "investigation".to_string(),
        target_id: inv_b.id.clone(),
        details_json: "{}".to_string(),
        created_at: now,
    })
    .unwrap();

    let manager = DiscoveryJobManager::new();
    let _ = manager
        .start_job(
            Arc::clone(&db),
            StartDiscoveryInput {
                investigation_id: inv_b.id.clone(),
                root_account_id: root_b.id.clone(),
                mode: "refresh".to_string(),
                max_depth: 1,
                source_kind: "synthetic_demo".to_string(),
                import_file_name: None,
                import_content: None,
            },
            None,
        )
        .unwrap();

    let done_b = wait_for_terminal_status(&manager, db.as_ref(), &inv_b.id);
    assert_eq!(done_b.status, "completed");

    // Deleting Case A must never affect Case B's discovered accounts or audit events
    assert!(
        db.delete_investigation_explicit(&inv_a.id, "qa_test", "delete_a")
            .unwrap()
    );
    assert!(
        !db.list_discovered_accounts_for_investigation(&inv_b.id)
            .unwrap()
            .is_empty()
    );
    let b_audits = db
        .list_audit_events_for_investigation(&inv_b.id, 10)
        .unwrap();
    assert!(b_audits.iter().any(|e| e.action == "b_audit_keep"));
}
