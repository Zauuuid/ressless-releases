use desktop_lib::domain::*;
use desktop_lib::infrastructure::database::Database;
use desktop_lib::infrastructure::database::migrations::{migrations, run_migrations};
use rusqlite::Connection;
use tempfile::TempDir;

fn ts(s: &str) -> String {
    s.to_string()
}

#[test]
fn migrations_validate_are_idempotent_and_report_sqlite_version() {
    migrations()
        .validate()
        .expect("migrations must be valid");

    let mut conn = Connection::open_in_memory().expect("in-memory sqlite");
    run_migrations(&mut conn).expect("first migration");
    run_migrations(&mut conn).expect("idempotent second migration");

    let user_version: i64 = conn
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("user_version");
    assert_eq!(user_version, 4);

    let db = Database::open_in_memory().expect("open_in_memory");
    let version = db.sqlite_version().expect("sqlite_version");
    println!("Bundled SQLite version: {version}");
    assert!(!version.is_empty());
    db.verify_integrity().expect("integrity check");
}

#[test]
fn canonical_identity_rules_and_subject_account_separation() {
    assert_eq!(
        canonical_account_key(" Instagram ", Some("12345"), Some("@ignored")).unwrap(),
        "instagram:id:12345"
    );
    assert_eq!(
        canonical_account_key("TikTok", None, Some(" @Alice_Example ")).unwrap(),
        "tiktok:handle:alice_example"
    );
    assert!(canonical_account_key("instagram", None, None).is_err());
    assert!(canonical_account_key("", Some("1"), None).is_err());

    let db = Database::open_in_memory().unwrap();
    let now = now_utc_rfc3339().unwrap();

    let inv = Investigation {
        id: new_id(),
        title: "Case Alpha".to_string(),
        description: None,
        status: InvestigationStatus::Active,
        retention_days: Some(30),
        created_at: now.clone(),
        updated_at: now.clone(),
    };
    db.create_investigation(&inv).unwrap();

    let subj1 = Subject {
        id: new_id(),
        investigation_id: inv.id.clone(),
        display_label: "Subject One".to_string(),
        notes: None,
        created_at: now.clone(),
        updated_at: now.clone(),
    };
    let subj2 = Subject {
        id: new_id(),
        investigation_id: inv.id.clone(),
        display_label: "Subject Two".to_string(),
        notes: Some("Distinct human label".to_string()),
        created_at: now.clone(),
        updated_at: now.clone(),
    };
    db.create_subject(&subj1).unwrap();
    db.create_subject(&subj2).unwrap();

    let acc = Account {
        id: new_id(),
        platform: "instagram".to_string(),
        platform_account_id: Some("ig-999".to_string()),
        canonical_key: canonical_account_key("instagram", Some("ig-999"), Some("shared")).unwrap(),
        primary_handle: Some("shared".to_string()),
        display_name: Some("Shared Account".to_string()),
        created_at: now.clone(),
        updated_at: now.clone(),
    };
    db.create_account(&acc).unwrap();

    // Duplicate (platform, platform_account_id) must be rejected even with a different canonical_key
    let dup_pid = Account {
        id: new_id(),
        platform: "instagram".to_string(),
        platform_account_id: Some("ig-999".to_string()),
        canonical_key: "instagram:custom:999".to_string(),
        primary_handle: Some("other".to_string()),
        display_name: None,
        created_at: now.clone(),
        updated_at: now.clone(),
    };
    assert!(matches!(db.create_account(&dup_pid), Err(DomainError::Conflict)));

    // Two subjects can link to the same account with explicit provenance & review status
    db.link_subject_account(&SubjectAccountLink {
        id: new_id(),
        subject_id: subj1.id.clone(),
        account_id: acc.id.clone(),
        link_type: "suspected_owner".to_string(),
        confidence: "medium".to_string(),
        provenance: "user_entry".to_string(),
        review_status: LinkReviewStatus::Unreviewed,
        created_at: now.clone(),
        updated_at: now.clone(),
    })
    .unwrap();
    db.link_subject_account(&SubjectAccountLink {
        id: new_id(),
        subject_id: subj2.id.clone(),
        account_id: acc.id.clone(),
        link_type: "confirmed_owner".to_string(),
        confidence: "high".to_string(),
        provenance: "official_api".to_string(),
        review_status: LinkReviewStatus::Confirmed,
        created_at: now.clone(),
        updated_at: now.clone(),
    })
    .unwrap();

    assert_eq!(db.list_links_for_subject(&subj1.id).unwrap().len(), 1);
    assert_eq!(db.list_links_for_subject(&subj2.id).unwrap().len(), 1);
}

#[test]
fn canonical_relationship_keys_and_observation_history_semantics() {
    let directed_ab =
        canonical_relationship_key("acc-b", "acc-a", "follows", RelationshipDirection::Directed)
            .unwrap();
    let directed_ba =
        canonical_relationship_key("acc-a", "acc-b", "follows", RelationshipDirection::Directed)
            .unwrap();
    assert_ne!(directed_ab, directed_ba);

    let undir_ab =
        canonical_relationship_key("acc-b", "acc-a", "mutual", RelationshipDirection::Undirected)
            .unwrap();
    let undir_ba =
        canonical_relationship_key("acc-a", "acc-b", "mutual", RelationshipDirection::Undirected)
            .unwrap();
    assert_eq!(undir_ab, undir_ba);

    let db = Database::open_in_memory().unwrap();
    let t1 = ts("2026-12-20T10:00:00Z");
    let t2 = ts("2026-12-20T11:00:00Z");

    let a1 = Account {
        id: "acc-1".to_string(),
        platform: "tiktok".to_string(),
        platform_account_id: Some("1".to_string()),
        canonical_key: "tiktok:id:1".to_string(),
        primary_handle: Some("u1".to_string()),
        display_name: None,
        created_at: t1.clone(),
        updated_at: t1.clone(),
    };
    let a2 = Account {
        id: "acc-2".to_string(),
        platform: "tiktok".to_string(),
        platform_account_id: Some("2".to_string()),
        canonical_key: "tiktok:id:2".to_string(),
        primary_handle: Some("u2".to_string()),
        display_name: None,
        created_at: t1.clone(),
        updated_at: t1.clone(),
    };
    db.create_account(&a1).unwrap();
    db.create_account(&a2).unwrap();

    let rel_key =
        canonical_relationship_key(&a1.id, &a2.id, "follows", RelationshipDirection::Directed)
            .unwrap();
    let rel = Relationship {
        id: "rel-1".to_string(),
        source_account_id: a1.id.clone(),
        target_account_id: a2.id.clone(),
        relationship_type: "follows".to_string(),
        direction: RelationshipDirection::Directed,
        canonical_key: rel_key.clone(),
        first_seen_at: t1.clone(),
        last_seen_at: Some(t1.clone()),
        last_checked_at: Some(t1.clone()),
        created_at: t1.clone(),
    };
    db.upsert_relationship(&rel).unwrap();

    // A later partial/failed check updates last_checked_at without erasing last_seen_at
    assert!(
        db.update_relationship_check_times(&rel.id, None, &t2)
            .unwrap()
    );
    let loaded = db
        .get_relationship_by_canonical_key(&rel_key)
        .unwrap()
        .unwrap();
    assert_eq!(loaded.last_seen_at.as_deref(), Some("2026-12-20T10:00:00Z"));
    assert_eq!(loaded.last_checked_at.as_deref(), Some("2026-12-20T11:00:00Z"));

    // Both historical observations are preserved
    db.record_relationship_observation(&RelationshipObservation {
        id: new_id(),
        relationship_id: rel.id.clone(),
        run_id: None,
        source: "mock_connector".to_string(),
        authorization_scope: "public_profile".to_string(),
        observation_state: ObservationState::ObservedPresent,
        scan_completeness: ScanCompleteness::Complete,
        observed_at: t1.clone(),
        created_at: t1,
    })
    .unwrap();
    db.record_relationship_observation(&RelationshipObservation {
        id: new_id(),
        relationship_id: rel.id.clone(),
        run_id: None,
        source: "mock_connector".to_string(),
        authorization_scope: "public_profile".to_string(),
        observation_state: ObservationState::Unavailable,
        scan_completeness: ScanCompleteness::Partial,
        observed_at: t2.clone(),
        created_at: t2,
    })
    .unwrap();

    let obs = db.list_relationship_observations(&rel.id).unwrap();
    assert_eq!(obs.len(), 2);
    assert_eq!(obs[0].observation_state, ObservationState::Unavailable);
    assert_eq!(obs[1].observation_state, ObservationState::ObservedPresent);
}

#[test]
fn persistence_survives_restart_across_all_17_entities() {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("ressless.sqlite");
    let t1 = ts("2026-12-20T12:00:00Z");

    let inv_id = new_id();
    let subj_id = new_id();
    let acc1_id = new_id();
    let acc2_id = new_id();
    let rel_id = new_id();
    let run_id = new_id();
    let snap_id = new_id();

    {
        let db = Database::open(&db_path).unwrap();

        db.create_investigation(&Investigation {
            id: inv_id.clone(),
            title: "Restart Test".to_string(),
            description: Some("All 17 entities".to_string()),
            status: InvestigationStatus::Active,
            retention_days: Some(90),
            created_at: t1.clone(),
            updated_at: t1.clone(),
        })
        .unwrap();

        db.create_subject(&Subject {
            id: subj_id.clone(),
            investigation_id: inv_id.clone(),
            display_label: "Person A".to_string(),
            notes: None,
            created_at: t1.clone(),
            updated_at: t1.clone(),
        })
        .unwrap();

        let a1 = Account {
            id: acc1_id.clone(),
            platform: "instagram".to_string(),
            platform_account_id: Some("100".to_string()),
            canonical_key: canonical_account_key("instagram", Some("100"), None).unwrap(),
            primary_handle: Some("handle_a".to_string()),
            display_name: Some("Alpha".to_string()),
            created_at: t1.clone(),
            updated_at: t1.clone(),
        };
        let a2 = Account {
            id: acc2_id.clone(),
            platform: "instagram".to_string(),
            platform_account_id: Some("200".to_string()),
            canonical_key: canonical_account_key("instagram", Some("200"), None).unwrap(),
            primary_handle: Some("handle_b".to_string()),
            display_name: Some("Beta".to_string()),
            created_at: t1.clone(),
            updated_at: t1.clone(),
        };
        db.create_account(&a1).unwrap();
        db.create_account(&a2).unwrap();

        db.link_subject_account(&SubjectAccountLink {
            id: new_id(),
            subject_id: subj_id.clone(),
            account_id: acc1_id.clone(),
            link_type: "primary".to_string(),
            confidence: "high".to_string(),
            provenance: "user_confirmed".to_string(),
            review_status: LinkReviewStatus::Confirmed,
            created_at: t1.clone(),
            updated_at: t1.clone(),
        })
        .unwrap();

        db.add_account_alias(&AccountAlias {
            id: new_id(),
            account_id: acc1_id.clone(),
            handle: "old_handle_a".to_string(),
            observed_from: t1.clone(),
            observed_until: None,
            source: "manual_import".to_string(),
            created_at: t1.clone(),
        })
        .unwrap();

        db.upsert_relationship(&Relationship {
            id: rel_id.clone(),
            source_account_id: acc1_id.clone(),
            target_account_id: acc2_id.clone(),
            relationship_type: "follows".to_string(),
            direction: RelationshipDirection::Directed,
            canonical_key: canonical_relationship_key(
                &acc1_id,
                &acc2_id,
                "follows",
                RelationshipDirection::Directed,
            )
            .unwrap(),
            first_seen_at: t1.clone(),
            last_seen_at: Some(t1.clone()),
            last_checked_at: Some(t1.clone()),
            created_at: t1.clone(),
        })
        .unwrap();

        db.create_run(&ExplorationRun {
            id: run_id.clone(),
            investigation_id: inv_id.clone(),
            root_account_id: acc1_id.clone(),
            mode: ExplorationMode::Refresh,
            max_depth: 2,
            max_accounts: 100,
            max_edges: 200,
            requested_fields_json: r#"["profile","follows"]"#.to_string(),
            budgets_json: r#"{"maxRequests":50}"#.to_string(),
            status: ExplorationRunStatus::Running,
            started_at: Some(t1.clone()),
            ended_at: None,
            created_at: t1.clone(),
        })
        .unwrap();

        db.add_run_member(&ExplorationRunMember {
            id: new_id(),
            run_id: run_id.clone(),
            entity_type: RunMemberEntityType::Account,
            entity_id: acc2_id.clone(),
            discovered_depth: 1,
            inclusion_reason: "follows".to_string(),
            created_at: t1.clone(),
        })
        .unwrap();

        db.record_relationship_observation(&RelationshipObservation {
            id: new_id(),
            relationship_id: rel_id.clone(),
            run_id: Some(run_id.clone()),
            source: "official_api".to_string(),
            authorization_scope: "basic".to_string(),
            observation_state: ObservationState::ObservedPresent,
            scan_completeness: ScanCompleteness::Complete,
            observed_at: t1.clone(),
            created_at: t1.clone(),
        })
        .unwrap();

        db.record_account_observation(&AccountObservation {
            id: new_id(),
            account_id: acc1_id.clone(),
            run_id: Some(run_id.clone()),
            field_name: "bio".to_string(),
            field_value_json: Some(r#""Researcher""#.to_string()),
            source: "official_api".to_string(),
            authorization_scope: "basic".to_string(),
            observation_state: ObservationState::ObservedPresent,
            scan_completeness: ScanCompleteness::Complete,
            freshness_policy: "24h".to_string(),
            observed_at: t1.clone(),
            last_checked_at: t1.clone(),
            created_at: t1.clone(),
        })
        .unwrap();

        db.enqueue_job(&CollectionJob {
            id: new_id(),
            run_id: run_id.clone(),
            idempotency_key: format!("{run_id}:acc:{acc2_id}"),
            job_type: "fetch_neighbors".to_string(),
            payload_json: r#"{"depth":1}"#.to_string(),
            state: CollectionJobState::Queued,
            attempt_count: 0,
            max_attempts: 3,
            next_eligible_at: t1.clone(),
            last_error_code: None,
            created_at: t1.clone(),
            updated_at: t1.clone(),
        })
        .unwrap();

        db.upsert_capability(&ConnectorCapability {
            id: new_id(),
            connector_id: "instagram_graph".to_string(),
            version: "1.0.0".to_string(),
            capabilities_json: r#"{"ownProfile":true}"#.to_string(),
            verified_at: t1.clone(),
            source_doc_url: "https://developers.facebook.com/docs/instagram-platform".to_string(),
            updated_at: t1.clone(),
        })
        .unwrap();

        db.create_snapshot(&Snapshot {
            id: snap_id.clone(),
            investigation_id: inv_id.clone(),
            run_id: Some(run_id.clone()),
            schema_version: "1.0".to_string(),
            source_reference: "run:1".to_string(),
            summary_json: r#"{"accounts":2}"#.to_string(),
            created_at: t1.clone(),
        })
        .unwrap();

        db.add_evidence_item(&EvidenceItem {
            id: new_id(),
            investigation_id: inv_id.clone(),
            snapshot_id: Some(snap_id.clone()),
            item_type: "json_record".to_string(),
            content_hash: "sha256:abcd".to_string(),
            source_uri: Some("official_api://profile".to_string()),
            custody_notes: Some("captured locally".to_string()),
            observed_at: t1.clone(),
            created_at: t1.clone(),
        })
        .unwrap();

        db.record_audit_event(&AuditEvent {
            id: new_id(),
            actor: "local_user".to_string(),
            action: "create_investigation".to_string(),
            target_type: "investigation".to_string(),
            target_id: inv_id.clone(),
            details_json: "{}".to_string(),
            created_at: t1.clone(),
        })
        .unwrap();

        db.record_archive(&ArchiveRecord {
            id: new_id(),
            investigation_id: inv_id.clone(),
            file_path: "archive_01.zip".to_string(),
            format_version: "1".to_string(),
            checksum: "sha256:ef01".to_string(),
            manifest_json: "{}".to_string(),
            restore_status: ArchiveRestoreStatus::Created,
            created_at: t1.clone(),
        })
        .unwrap();

        db.set_setting(&AppSetting {
            key: "ui.locale".to_string(),
            value_json: r#""ar""#.to_string(),
            updated_at: t1.clone(),
        })
        .unwrap();
    }

    // Reopen database after drop and verify all 17 entities persisted
    let db = Database::open(&db_path).unwrap();
    assert!(db.get_investigation(&inv_id).unwrap().is_some());
    assert_eq!(db.list_subjects_for_investigation(&inv_id).unwrap().len(), 1);
    assert!(db.get_account(&acc1_id).unwrap().is_some());
    assert_eq!(db.list_links_for_subject(&subj_id).unwrap().len(), 1);
    assert_eq!(db.list_account_aliases(&acc1_id).unwrap().len(), 1);
    assert_eq!(
        db.list_relationships_from_account(&acc1_id, Some("follows"))
            .unwrap()
            .len(),
        1
    );
    assert!(db.get_run(&run_id).unwrap().is_some());
    assert_eq!(db.list_run_members(&run_id).unwrap().len(), 1);
    assert_eq!(db.list_relationship_observations(&rel_id).unwrap().len(), 1);
    assert_eq!(db.list_account_observations(&acc1_id, "bio").unwrap().len(), 1);
    assert_eq!(db.list_eligible_jobs(&t1, 10).unwrap().len(), 1);
    assert!(
        db.get_capability("instagram_graph", "1.0.0")
            .unwrap()
            .is_some()
    );
    assert_eq!(db.list_snapshots(&inv_id).unwrap().len(), 1);
    assert_eq!(db.list_evidence_items(&inv_id).unwrap().len(), 1);
    assert_eq!(db.list_audit_events(10).unwrap().len(), 1);
    assert_eq!(db.list_archives(&inv_id).unwrap().len(), 1);
    assert_eq!(
        db.get_setting("ui.locale").unwrap().unwrap().value_json,
        r#""ar""#
    );
}

#[test]
fn backup_restore_roundtrip_corrupt_rejection_and_unc_path_guard() {
    let unc = std::path::Path::new(r"\\server\share\ressless.sqlite");
    assert!(matches!(
        Database::open(unc),
        Err(DomainError::UnsupportedDatabasePath)
    ));

    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("live.sqlite");
    let backup_path = dir.path().join("backup.sqlite");
    let corrupt_path = dir.path().join("corrupt.sqlite");

    let db = Database::open(&db_path).unwrap();
    let now = now_utc_rfc3339().unwrap();
    let inv_original = Investigation {
        id: new_id(),
        title: "Before Backup".to_string(),
        description: None,
        status: InvestigationStatus::Active,
        retention_days: None,
        created_at: now.clone(),
        updated_at: now.clone(),
    };
    db.create_investigation(&inv_original).unwrap();
    db.backup_to(&backup_path).unwrap();

    // Mutate live DB after backup
    let inv_after = Investigation {
        id: new_id(),
        title: "After Backup".to_string(),
        description: None,
        status: InvestigationStatus::Active,
        retention_days: None,
        created_at: now.clone(),
        updated_at: now,
    };
    db.create_investigation(&inv_after).unwrap();
    assert_eq!(db.list_investigations().unwrap().len(), 2);

    // Corrupt backup must be rejected without damaging live DB
    std::fs::write(&corrupt_path, b"not a sqlite file").unwrap();
    assert!(db.restore_from(&corrupt_path).is_err());
    assert_eq!(db.list_investigations().unwrap().len(), 2);

    // Valid backup restores exact pre-mutation state
    db.restore_from(&backup_path).unwrap();
    db.verify_integrity().unwrap();
    let list = db.list_investigations().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id, inv_original.id);
}

#[test]
fn explicit_deletion_and_retention_purge_workflows() {
    let db = Database::open_in_memory().unwrap();
    let old_ts = ts("2026-10-01T00:00:00Z");
    let now_ts = ts("2026-12-20T00:00:00Z");

    let acc = Account {
        id: new_id(),
        platform: "instagram".to_string(),
        platform_account_id: Some("keep-me".to_string()),
        canonical_key: "instagram:id:keep-me".to_string(),
        primary_handle: Some("keepme".to_string()),
        display_name: None,
        created_at: old_ts.clone(),
        updated_at: old_ts.clone(),
    };
    db.create_account(&acc).unwrap();

    let inv_explicit = Investigation {
        id: new_id(),
        title: "Explicit Delete".to_string(),
        description: None,
        status: InvestigationStatus::Active,
        retention_days: None,
        created_at: old_ts.clone(),
        updated_at: old_ts.clone(),
    };
    db.create_investigation(&inv_explicit).unwrap();
    db.create_subject(&Subject {
        id: new_id(),
        investigation_id: inv_explicit.id.clone(),
        display_label: "S".to_string(),
        notes: None,
        created_at: old_ts.clone(),
        updated_at: old_ts.clone(),
    })
    .unwrap();

    assert!(
        db.delete_investigation_explicit(&inv_explicit.id, "owner", "case_closed")
            .unwrap()
    );
    assert!(db.get_investigation(&inv_explicit.id).unwrap().is_none());
    assert!(
        db.list_subjects_for_investigation(&inv_explicit.id)
            .unwrap()
            .is_empty()
    );
    // Canonical account preserved
    assert!(db.get_account(&acc.id).unwrap().is_some());

    // Retention purge
    let inv_expired = Investigation {
        id: new_id(),
        title: "Expired".to_string(),
        description: None,
        status: InvestigationStatus::PendingDeletion,
        retention_days: Some(30),
        created_at: old_ts.clone(),
        updated_at: old_ts.clone(),
    };
    let inv_not_expired = Investigation {
        id: new_id(),
        title: "Not Expired".to_string(),
        description: None,
        status: InvestigationStatus::PendingDeletion,
        retention_days: Some(30),
        created_at: now_ts.clone(),
        updated_at: now_ts.clone(),
    };
    db.create_investigation(&inv_expired).unwrap();
    db.create_investigation(&inv_not_expired).unwrap();

    let purged = db.purge_expired_investigations(&now_ts, "retention_job").unwrap();
    assert_eq!(purged, 1);
    assert!(db.get_investigation(&inv_expired.id).unwrap().is_none());
    assert!(db.get_investigation(&inv_not_expired.id).unwrap().is_some());
    assert_eq!(db.list_audit_events(10).unwrap().len(), 2);
}

#[test]
fn settings_reject_secrets_and_errors_do_not_leak_payloads() {
    let db = Database::open_in_memory().unwrap();
    let secret_payload = "super_secret_oauth_value_12345";

    for forbidden_key in [
        "instagram.access_token",
        "oauth.client_secret",
        "user.password",
        "session.cookie",
        "api_key",
    ] {
        let err = db
            .set_setting(&AppSetting {
                key: forbidden_key.to_string(),
                value_json: format!(r#""{secret_payload}""#),
                updated_at: ts("2026-12-20T00:00:00Z"),
            })
            .unwrap_err();
        assert!(matches!(err, DomainError::SecretNotAllowedInSettings));
        assert!(!err.to_string().contains(secret_payload));
    }
}

#[test]
fn explain_query_plan_uses_indexes_for_core_lookups() {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("plan.sqlite");
    let _db = Database::open(&db_path).unwrap();
    let conn = Connection::open(&db_path).unwrap();

    let queries = [
        (
            "EXPLAIN QUERY PLAN SELECT id FROM accounts WHERE platform = 'instagram' AND platform_account_id = '123'",
            "idx_accounts_platform_id",
        ),
        (
            "EXPLAIN QUERY PLAN SELECT id FROM relationships WHERE source_account_id = 'a' AND relationship_type = 'follows'",
            "idx_relationships_source_type",
        ),
        (
            "EXPLAIN QUERY PLAN SELECT id FROM account_observations WHERE account_id = 'a' AND field_name = 'bio' ORDER BY observed_at DESC",
            "idx_acc_obs_acc_field_time",
        ),
        (
            "EXPLAIN QUERY PLAN SELECT id FROM collection_jobs WHERE state = 'queued' AND next_eligible_at <= '2026-12-20T00:00:00Z'",
            "idx_jobs_state_eligible",
        ),
    ];

    for (sql, expected_index) in queries {
        let mut stmt = conn.prepare(sql).unwrap();
        let details: Vec<String> = stmt
            .query_map([], |row| row.get::<_, String>(3))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        let combined = details.join(" | ");
        assert!(
            combined.contains(expected_index),
            "expected {expected_index} in query plan: {combined}"
        );
    }
}
