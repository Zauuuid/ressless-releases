use std::sync::Arc;

use desktop_lib::domain::*;
use desktop_lib::infrastructure::connectors::*;
use desktop_lib::infrastructure::database::Database;

fn setup_inv_and_root(db: &Database, platform: &str, pid: &str, handle: &str) -> (String, Account) {
    let now = "2026-12-20T12:00:00Z".to_string();
    let inv_id = new_id();
    db.create_investigation(&Investigation {
        id: inv_id.clone(),
        title: "Phase 4 Test".to_string(),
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
            platform: platform.to_string(),
            platform_account_id: Some(pid.to_string()),
            canonical_key: canonical_account_key(platform, Some(pid), Some(handle)).unwrap(),
            primary_handle: Some(handle.to_string()),
            display_name: None,
            created_at: now.clone(),
            updated_at: now,
        })
        .unwrap();

    (inv_id, root)
}

fn synth_neighbor(id: &str, handle: &str) -> DiscoveredNeighbor {
    DiscoveredNeighbor {
        platform: "synthetic".to_string(),
        platform_account_id: Some(id.to_string()),
        primary_handle: Some(handle.to_string()),
        display_name: Some(format!("Synth {id}")),
        relationship_type: "follows".to_string(),
        direction: RelationshipDirection::Directed,
    }
}

#[test]
fn capability_registry_queries_and_syncs_to_sqlite() {
    let db = Database::open_in_memory().unwrap();
    let mut registry = ConnectorRegistry::new();

    let mock = Arc::new(SyntheticMockConnector::new(RateBudgetPolicy::default()));
    let manual = Arc::new(
        ManualImportConnector::from_json("[]", 50, "2026-12-20T12:00:00Z").unwrap(),
    );

    registry.register(mock);
    registry.register(manual);

    assert_eq!(registry.list_metadata().len(), 2);
    assert_eq!(
        registry.support_for("synthetic_mock", DataCategory::Relationships),
        CapabilitySupport::Supported
    );
    assert_eq!(
        registry.support_for("synthetic_mock", DataCategory::PrivateContent),
        CapabilitySupport::Unsupported
    );
    assert_eq!(
        registry.support_for("manual_user_import", DataCategory::UserImport),
        CapabilitySupport::Supported
    );
    assert_eq!(
        registry.support_for("nonexistent", DataCategory::Relationships),
        CapabilitySupport::Unsupported
    );

    let synced = registry
        .sync_to_store(&db, "2026-12-20T12:00:00Z")
        .unwrap();
    assert_eq!(synced, 2);

    let persisted = db.get_capability("synthetic_mock", "1.0.0").unwrap().unwrap();
    assert_eq!(persisted.source_doc_url, "internal://tests/synthetic_mock");
    assert!(persisted.capabilities_json.contains("relationships"));
}

#[test]
fn adapter_handles_paging_duplicates_empty_results_and_provenance() {
    let db = Database::open_in_memory().unwrap();
    let clock = FixedClock::new("2026-12-20T12:00:00Z");
    let (inv_id, root) = setup_inv_and_root(&db, "synthetic", "root", "root_handle");

    let mock = Arc::new(SyntheticMockConnector::new(RateBudgetPolicy::default()));
    mock.set_response(
        "synthetic:id:root",
        None,
        Ok(ConnectorPage {
            neighbors: vec![synth_neighbor("n1", "n1"), synth_neighbor("n2", "n2")],
            next_cursor: Some("c2".to_string()),
            authorization_scope: "synthetic:read".to_string(),
            completeness: ScanCompleteness::Complete,
            provenance_source: "synthetic_mock".to_string(),
            observed_at: "2026-12-20T12:00:00Z".to_string(),
        }),
    );
    mock.set_response(
        "synthetic:id:root",
        Some("c2"),
        Ok(ConnectorPage {
            // Duplicate n1 across pages; n2 has empty results by default
            neighbors: vec![synth_neighbor("n1", "n1"), synth_neighbor("n3", "n3")],
            next_cursor: None,
            authorization_scope: "synthetic:read".to_string(),
            completeness: ScanCompleteness::Complete,
            provenance_source: "synthetic_mock".to_string(),
            observed_at: "2026-12-20T12:00:00Z".to_string(),
        }),
    );

    let adapter = ConnectorDiscoveryAdapter::new(mock, Arc::new(SystemMillisClock));
    let engine = DiscoveryEngine::new(&db, &clock);
    let summary = engine
        .start_run(
            &DiscoveryConfig {
                investigation_id: inv_id,
                root_account_id: root.id.clone(),
                mode: ExplorationMode::FullRecheck,
                requested_fields: vec!["follows".to_string()],
                budgets: DiscoveryBudgets {
                    max_depth: 2,
                    ..Default::default()
                },
                freshness_max_age_seconds: 3600,
            },
            &adapter,
            &DiscoveryControl::new(),
            &mut |_| {},
        )
        .unwrap();

    assert_eq!(summary.status, ExplorationRunStatus::Completed);
    assert_eq!(summary.accounts_discovered, 4); // root, n1, n2, n3
    assert_eq!(summary.relationships_discovered, 3);

    let rels = db.list_relationships_from_account(&root.id, None).unwrap();
    assert_eq!(rels.len(), 3);
    let obs = db.list_relationship_observations(&rels[0].id).unwrap();
    assert_eq!(obs[0].source, "synthetic_mock");
    assert_eq!(obs[0].authorization_scope, "synthetic:read");
}

#[test]
fn permission_denial_and_expired_auth_stop_without_false_absence() {
    assert_eq!(
        ConnectorError::PermissionDenied {
            scope: "follows".to_string()
        }
        .retry_class(),
        RetryClass::NonRetryableStopAuth
    );
    assert_eq!(
        ConnectorError::AuthorizationExpired.retry_class(),
        RetryClass::NonRetryableStopAuth
    );

    let db = Database::open_in_memory().unwrap();
    let clock = FixedClock::new("2026-12-20T12:00:00Z");
    let (inv_id, root) = setup_inv_and_root(&db, "synthetic", "root", "root_handle");

    let mock = Arc::new(SyntheticMockConnector::new(RateBudgetPolicy::default()));
    mock.set_response(
        "synthetic:id:root",
        None,
        Ok(ConnectorPage {
            neighbors: vec![synth_neighbor("n1", "n1")],
            next_cursor: None,
            authorization_scope: "synthetic:read".to_string(),
            completeness: ScanCompleteness::Complete,
            provenance_source: "synthetic_mock".to_string(),
            observed_at: "2026-12-20T12:00:00Z".to_string(),
        }),
    );

    let adapter = ConnectorDiscoveryAdapter::new(mock.clone(), Arc::new(SystemMillisClock));
    let engine = DiscoveryEngine::new(&db, &clock);

    // Seed initial relationship root -> n1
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
            &adapter,
            &DiscoveryControl::new(),
            &mut |_| {},
        )
        .unwrap();
    let calls_after_seed = mock.call_count();

    // 1) Expired auth must block BEFORE calling connector (0 additional calls)
    mock.set_auth_state(AuthState::Expired);
    let expired_summary = engine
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
            &adapter,
            &DiscoveryControl::new(),
            &mut |_| {},
        )
        .unwrap();
    assert_eq!(mock.call_count(), calls_after_seed);
    assert_eq!(expired_summary.inaccessible_or_unknown, 1);
    assert_eq!(expired_summary.absent_in_complete_scan, 0);

    // 2) PermissionDenied error from connector must stop without false absence
    mock.set_auth_state(AuthState::Authorized {
        scopes: vec!["synthetic:read".to_string()],
        expires_at: None,
    });
    mock.set_response(
        "synthetic:id:root",
        None,
        Err(ConnectorError::PermissionDenied {
            scope: "follows".to_string(),
        }),
    );
    let denied_summary = engine
        .start_run(
            &DiscoveryConfig {
                investigation_id: inv_id,
                root_account_id: root.id.clone(),
                mode: ExplorationMode::FullRecheck,
                requested_fields: vec![],
                budgets: DiscoveryBudgets {
                    max_depth: 1,
                    ..Default::default()
                },
                freshness_max_age_seconds: 3600,
            },
            &adapter,
            &DiscoveryControl::new(),
            &mut |_| {},
        )
        .unwrap();
    assert_eq!(denied_summary.inaccessible_or_unknown, 1);
    assert_eq!(denied_summary.absent_in_complete_scan, 0);

    let acc_obs = db.list_account_observations(&root.id, "neighbors").unwrap();
    assert!(acc_obs
        .iter()
        .any(|o| o.observation_state == ObservationState::NotAuthorized));
}

#[test]
fn rate_limiter_window_backoff_and_retry_classification() {
    let policy = RateBudgetPolicy {
        max_requests_per_window: 2,
        window_seconds: 10,
        base_backoff_ms: 500,
        max_backoff_ms: 5_000,
        max_retries: 3,
    };
    let clock = Arc::new(StepMillisClock::new(1_000));
    let limiter = SourceRateLimiter::new(policy.clone(), clock.clone());

    assert!(limiter.try_acquire().is_ok());
    assert!(limiter.try_acquire().is_ok());
    let wait_ms = limiter.try_acquire().unwrap_err();
    assert_eq!(wait_ms, 10_000);

    // Advance past 10s window -> budget resets
    clock.advance_ms(10_000);
    assert!(limiter.try_acquire().is_ok());

    // Backoff respects server retry_after_ms and caps at max_backoff_ms
    assert_eq!(limiter.compute_backoff_ms(0, None), 500);
    assert_eq!(limiter.compute_backoff_ms(1, None), 1_000);
    assert_eq!(limiter.compute_backoff_ms(0, Some(2_500)), 2_500);
    assert_eq!(limiter.compute_backoff_ms(5, Some(20_000)), 5_000);

    let rate_err = ConnectorError::RateLimited {
        retry_after_ms: Some(1_500),
    };
    assert_eq!(rate_err.retry_class(), RetryClass::Retryable);

    // Adapter maps RateLimited to TransientFailure { error_code: "rate_limited" }
    let mock = Arc::new(SyntheticMockConnector::new(policy));
    mock.set_response(
        "synthetic:id:root",
        None,
        Err(ConnectorError::RateLimited {
            retry_after_ms: Some(1_500),
        }),
    );
    let adapter = ConnectorDiscoveryAdapter::new(mock, Arc::new(StepMillisClock::new(0)));
    let acc = Account {
        id: new_id(),
        platform: "synthetic".to_string(),
        platform_account_id: Some("root".to_string()),
        canonical_key: "synthetic:id:root".to_string(),
        primary_handle: Some("root".to_string()),
        display_name: None,
        created_at: "2026-12-20T12:00:00Z".to_string(),
        updated_at: "2026-12-20T12:00:00Z".to_string(),
    };
    let res = adapter.fetch_neighbors(&acc, &[], None);
    assert_eq!(
        res,
        NeighborPageResult::TransientFailure {
            error_code: "rate_limited"
        }
    );
}

#[test]
fn partial_scan_from_connector_preserves_history_without_false_absence() {
    let db = Database::open_in_memory().unwrap();
    let clock = FixedClock::new("2026-12-20T12:00:00Z");
    let (inv_id, root) = setup_inv_and_root(&db, "synthetic", "root", "root_handle");

    let mock = Arc::new(SyntheticMockConnector::new(RateBudgetPolicy::default()));
    mock.set_response(
        "synthetic:id:root",
        None,
        Ok(ConnectorPage {
            neighbors: vec![synth_neighbor("n1", "n1"), synth_neighbor("n2", "n2")],
            next_cursor: None,
            authorization_scope: "synthetic:read".to_string(),
            completeness: ScanCompleteness::Complete,
            provenance_source: "synthetic_mock".to_string(),
            observed_at: "2026-12-20T12:00:00Z".to_string(),
        }),
    );

    let adapter = ConnectorDiscoveryAdapter::new(mock.clone(), Arc::new(SystemMillisClock));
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
            &adapter,
            &DiscoveryControl::new(),
            &mut |_| {},
        )
        .unwrap();

    // Partial scan omits n2 -> must NOT emit ObservedAbsentCompleteScan
    mock.set_response(
        "synthetic:id:root",
        None,
        Ok(ConnectorPage {
            neighbors: vec![synth_neighbor("n1", "n1")],
            next_cursor: None,
            authorization_scope: "synthetic:read".to_string(),
            completeness: ScanCompleteness::Partial,
            provenance_source: "synthetic_mock".to_string(),
            observed_at: "2026-12-20T12:30:00Z".to_string(),
        }),
    );
    let partial_summary = engine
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
            &adapter,
            &DiscoveryControl::new(),
            &mut |_| {},
        )
        .unwrap();
    assert_eq!(partial_summary.absent_in_complete_scan, 0);
}

#[test]
fn manual_csv_and_json_import_connectors_validate_and_paginate() {
    let csv = "\
source_platform,source_account_id,source_handle,target_platform,target_account_id,target_handle,relationship_type,direction
instagram,1,alice,instagram,2,bob,follows,directed
instagram,1,alice,instagram,3,carol,follows,directed
";
    let csv_conn = Arc::new(
        ManualImportConnector::from_csv(csv, 1, "2026-12-20T12:00:00Z").unwrap(),
    );

    let db = Database::open_in_memory().unwrap();
    let clock = FixedClock::new("2026-12-20T12:00:00Z");
    let (inv_id, root) = setup_inv_and_root(&db, "instagram", "1", "alice");

    let adapter = ConnectorDiscoveryAdapter::new(csv_conn, Arc::new(SystemMillisClock));
    let engine = DiscoveryEngine::new(&db, &clock);
    let summary = engine
        .start_run(
            &DiscoveryConfig {
                investigation_id: inv_id,
                root_account_id: root.id.clone(),
                mode: ExplorationMode::FullRecheck,
                requested_fields: vec![],
                budgets: DiscoveryBudgets {
                    max_depth: 1,
                    ..Default::default()
                },
                freshness_max_age_seconds: 3600,
            },
            &adapter,
            &DiscoveryControl::new(),
            &mut |_| {},
        )
        .unwrap();
    assert_eq!(summary.accounts_discovered, 3); // alice, bob, carol
    assert_eq!(summary.relationships_discovered, 2);

    let rels = db.list_relationships_from_account(&root.id, None).unwrap();
    let obs = db.list_relationship_observations(&rels[0].id).unwrap();
    assert_eq!(obs[0].source, "manual_user_import");
    assert_eq!(obs[0].authorization_scope, "user_supplied_import");

    // JSON import validation
    let json = r#"[
        {
            "sourcePlatform": "tiktok",
            "sourceAccountId": "10",
            "sourceHandle": "t1",
            "targetPlatform": "tiktok",
            "targetAccountId": "20",
            "targetHandle": "t2",
            "relationshipType": "mutual",
            "direction": "undirected"
        }
    ]"#;
    let json_conn = ManualImportConnector::from_json(json, 10, "2026-12-20T12:00:00Z").unwrap();
    assert_eq!(json_conn.auth_state(), AuthState::NotRequired);

    // Malformed CSV and oversized payload rejected
    assert!(matches!(
        ManualImportConnector::from_csv("bad,header", 10, "2026-12-20T12:00:00Z"),
        Err(ConnectorError::InvalidImportData { .. })
    ));
    let oversized = "x".repeat(MAX_IMPORT_BYTES + 1);
    assert!(matches!(
        ManualImportConnector::from_json(&oversized, 10, "2026-12-20T12:00:00Z"),
        Err(ConnectorError::InvalidImportData { .. })
    ));
}
