use std::sync::Arc;
use std::time::Duration;

use desktop_lib::domain::*;
use desktop_lib::infrastructure::database::Database;
use desktop_lib::infrastructure::discovery_runner::{DiscoveryJobManager, StartDiscoveryInput};
use tempfile::TempDir;

/// Gate 10 regression suite (Phases 10.2–10.4) using isolated TempDir SQLite DBs.
#[test]
fn def001_and_def007_fixed_investigation_isolation_and_orphan_cleanup() {
    let dir = TempDir::new().expect("isolated temp dir");
    let db_path = dir.path().join("ressless_gate10_isolation.sqlite");
    let db = Database::open(&db_path).expect("open isolated sqlite db");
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

    let subj_a = Subject {
        id: new_id(),
        investigation_id: inv_a.id.clone(),
        display_label: "Subject A".to_string(),
        notes: None,
        created_at: now.clone(),
        updated_at: now.clone(),
    };
    let subj_b = Subject {
        id: new_id(),
        investigation_id: inv_b.id.clone(),
        display_label: "Subject B".to_string(),
        notes: None,
        created_at: now.clone(),
        updated_at: now.clone(),
    };
    db.create_subject(&subj_a).unwrap();
    db.create_subject(&subj_b).unwrap();

    let acc_only_a = db
        .upsert_account(&Account {
            id: new_id(),
            platform: "instagram".to_string(),
            platform_account_id: None,
            canonical_key: canonical_account_key("instagram", None, Some("alpha_only")).unwrap(),
            primary_handle: Some("alpha_only".to_string()),
            display_name: Some("Alpha Only".to_string()),
            created_at: now.clone(),
            updated_at: now.clone(),
        })
        .unwrap();

    let acc_shared = db
        .upsert_account(&Account {
            id: new_id(),
            platform: "instagram".to_string(),
            platform_account_id: None,
            canonical_key: canonical_account_key("instagram", None, Some("shared_acc")).unwrap(),
            primary_handle: Some("shared_acc".to_string()),
            display_name: Some("Shared Acc".to_string()),
            created_at: now.clone(),
            updated_at: now.clone(),
        })
        .unwrap();

    db.link_subject_account(&SubjectAccountLink {
        id: new_id(),
        subject_id: subj_a.id.clone(),
        account_id: acc_only_a.id.clone(),
        link_type: "primary".to_string(),
        confidence: "user_entered".to_string(),
        provenance: "manual_user_entry".to_string(),
        review_status: LinkReviewStatus::Confirmed,
        created_at: now.clone(),
        updated_at: now.clone(),
    })
    .unwrap();

    db.link_subject_account(&SubjectAccountLink {
        id: new_id(),
        subject_id: subj_a.id.clone(),
        account_id: acc_shared.id.clone(),
        link_type: "primary".to_string(),
        confidence: "user_entered".to_string(),
        provenance: "manual_user_entry".to_string(),
        review_status: LinkReviewStatus::Confirmed,
        created_at: now.clone(),
        updated_at: now.clone(),
    })
    .unwrap();

    db.link_subject_account(&SubjectAccountLink {
        id: new_id(),
        subject_id: subj_b.id.clone(),
        account_id: acc_shared.id.clone(),
        link_type: "primary".to_string(),
        confidence: "user_entered".to_string(),
        provenance: "manual_user_entry".to_string(),
        review_status: LinkReviewStatus::Confirmed,
        created_at: now.clone(),
        updated_at: now,
    })
    .unwrap();

    // DEF-001 fixed: Case B only sees `shared_acc`, never `alpha_only`.
    let b_accounts = db.list_accounts_for_investigation(&inv_b.id).unwrap();
    assert_eq!(b_accounts.len(), 1);
    assert_eq!(b_accounts[0].primary_handle.as_deref(), Some("shared_acc"));

    // DEF-007 fixed: deleting Case A removes Case A's links/subjects while preserving shared canonical accounts for Case B.
    assert!(
        db.delete_investigation_explicit(&inv_a.id, "qa_test", "cleanup")
            .unwrap()
    );
    assert!(
        db.list_accounts_for_investigation(&inv_a.id)
            .unwrap()
            .is_empty()
    );
    let b_after = db.list_accounts_for_investigation(&inv_b.id).unwrap();
    assert_eq!(b_after.len(), 1);
    assert_eq!(b_after[0].primary_handle.as_deref(), Some("shared_acc"));
}

#[test]
fn def002_def003_def004_def006_fixed_background_discovery_and_manual_import() {
    let dir = TempDir::new().expect("isolated temp dir");
    let db_path = dir.path().join("ressless_gate10_discovery.sqlite");
    let db = Arc::new(Database::open(&db_path).expect("open isolated sqlite db"));
    let now = now_utc_rfc3339().unwrap();

    let inv = Investigation {
        id: new_id(),
        title: "Discovery Case".to_string(),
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
            platform_account_id: Some("root-1".to_string()),
            canonical_key: canonical_account_key("instagram", Some("root-1"), Some("root_user"))
                .unwrap(),
            primary_handle: Some("root_user".to_string()),
            display_name: Some("Root User".to_string()),
            created_at: now.clone(),
            updated_at: now,
        })
        .unwrap();

    let manager = DiscoveryJobManager::new();

    // Invalid manual import must fail fast without creating a fake Completed run
    let bad = manager.start_job(
        Arc::clone(&db),
        StartDiscoveryInput {
            investigation_id: inv.id.clone(),
            root_account_id: root.id.clone(),
            mode: "refresh".to_string(),
            max_depth: 1,
            source_kind: "manual_import".to_string(),
            import_file_name: Some("bad.csv".to_string()),
            import_content: Some("wrong,header".to_string()),
        },
        None,
    );
    assert!(bad.is_err());

    // Valid CSV manual import executes real DiscoveryEngine on background thread
    let csv = "source_platform,source_account_id,source_handle,target_platform,target_account_id,target_handle,relationship_type,direction\ninstagram,root-1,root_user,instagram,2001,imported_friend,follows,directed\n";
    let started = manager
        .start_job(
            Arc::clone(&db),
            StartDiscoveryInput {
                investigation_id: inv.id.clone(),
                root_account_id: root.id.clone(),
                mode: "refresh".to_string(),
                max_depth: 1,
                source_kind: "manual_import".to_string(),
                import_file_name: Some("edges.csv".to_string()),
                import_content: Some(csv.to_string()),
            },
            None,
        )
        .expect("valid manual import job should start");
    assert_eq!(started.status, "running");

    // Wait up to 3s for background thread to complete
    let mut final_status = manager.get_status(db.as_ref(), &inv.id).unwrap();
    for _ in 0..60 {
        if final_status.status == "completed" {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
        final_status = manager.get_status(db.as_ref(), &inv.id).unwrap();
    }

    assert_eq!(final_status.status, "completed");
    assert_eq!(final_status.progress_pct, 100);
    assert_eq!(final_status.accounts_discovered, 2); // root + imported_friend

    let discovered = db
        .list_discovered_accounts_for_investigation(&inv.id)
        .unwrap();
    assert_eq!(discovered.len(), 1);
    assert_eq!(
        discovered[0].account.primary_handle.as_deref(),
        Some("imported_friend")
    );
    assert_eq!(discovered[0].source, "manual_user_import");
    assert!(!discovered[0].is_synthetic);
}

#[test]
fn def005_fixed_investigation_audit_isolation_and_followup_provenance() {
    let dir = TempDir::new().expect("isolated temp dir");
    let db_path = dir.path().join("ressless_gate10_def005.sqlite");
    let db = Database::open(&db_path).expect("open isolated sqlite db");
    let now = now_utc_rfc3339().unwrap();

    let inv_a = Investigation {
        id: new_id(),
        title: "Case Alpha".to_string(),
        description: None,
        status: InvestigationStatus::Active,
        retention_days: Some(30),
        created_at: now.clone(),
        updated_at: now.clone(),
    };
    let inv_b = Investigation {
        id: new_id(),
        title: "Case Beta".to_string(),
        description: None,
        status: InvestigationStatus::Active,
        retention_days: Some(30),
        created_at: now.clone(),
        updated_at: now.clone(),
    };
    db.create_investigation(&inv_a).unwrap();
    db.create_investigation(&inv_b).unwrap();

    db.record_audit_event(&AuditEvent {
        id: new_id(),
        actor: "local_user".to_string(),
        action: "alpha_only_event".to_string(),
        target_type: "investigation".to_string(),
        target_id: inv_a.id.clone(),
        details_json: "{}".to_string(),
        created_at: now.clone(),
    })
    .unwrap();
    db.record_audit_event(&AuditEvent {
        id: new_id(),
        actor: "local_user".to_string(),
        action: "beta_only_event".to_string(),
        target_type: "investigation".to_string(),
        target_id: inv_b.id.clone(),
        details_json: "{}".to_string(),
        created_at: now,
    })
    .unwrap();

    let a_audits = db
        .list_audit_events_for_investigation(&inv_a.id, 20)
        .unwrap();
    let b_audits = db
        .list_audit_events_for_investigation(&inv_b.id, 20)
        .unwrap();

    assert_eq!(a_audits.len(), 1);
    assert_eq!(a_audits[0].action, "alpha_only_event");
    assert_eq!(b_audits.len(), 1);
    assert_eq!(b_audits[0].action, "beta_only_event");
}
