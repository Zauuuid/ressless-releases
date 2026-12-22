use desktop_lib::domain::*;
use desktop_lib::infrastructure::database::Database;

fn make_obs(
    account_id: &str,
    field_name: &str,
    value_json: Option<&str>,
    state: ObservationState,
    completeness: ScanCompleteness,
    observed_at: &str,
) -> AccountObservation {
    AccountObservation {
        id: new_id(),
        account_id: account_id.to_string(),
        run_id: None,
        field_name: field_name.to_string(),
        field_value_json: value_json.map(str::to_string),
        source: "synthetic_mock".to_string(),
        authorization_scope: "public_profile".to_string(),
        observation_state: state,
        scan_completeness: completeness,
        freshness_policy: "24h".to_string(),
        observed_at: observed_at.to_string(),
        last_checked_at: observed_at.to_string(),
        created_at: observed_at.to_string(),
    }
}

#[test]
fn deterministic_account_field_diffs_preserve_history_on_incomplete_refresh() {
    let acc_id = "acc-1";
    let observations = vec![
        // bio: Added -> Changed
        make_obs(
            acc_id,
            "bio",
            Some(r#""Initial bio""#),
            ObservationState::ObservedPresent,
            ScanCompleteness::Complete,
            "2026-12-20T10:00:00Z",
        ),
        make_obs(
            acc_id,
            "bio",
            Some(r#""Updated bio""#),
            ObservationState::ObservedPresent,
            ScanCompleteness::Complete,
            "2026-12-20T11:00:00Z",
        ),
        // location: Present -> Partial absent (MUST be Unknown, preserving previous value!)
        make_obs(
            acc_id,
            "location",
            Some(r#""Riyadh""#),
            ObservationState::ObservedPresent,
            ScanCompleteness::Complete,
            "2026-12-20T10:00:00Z",
        ),
        make_obs(
            acc_id,
            "location",
            None,
            ObservationState::ObservedAbsentCompleteScan,
            ScanCompleteness::Partial,
            "2026-12-20T11:00:00Z",
        ),
        // website: Present -> Complete scan absent -> RemovedAfterCompleteCheck (preserving prior)
        make_obs(
            acc_id,
            "website",
            Some(r#""https://example.com""#),
            ObservationState::ObservedPresent,
            ScanCompleteness::Complete,
            "2026-12-20T10:00:00Z",
        ),
        make_obs(
            acc_id,
            "website",
            None,
            ObservationState::ObservedAbsentCompleteScan,
            ScanCompleteness::Complete,
            "2026-12-20T11:00:00Z",
        ),
        // followers_count: NotAuthorized -> Unavailable
        make_obs(
            acc_id,
            "followers_count",
            None,
            ObservationState::NotAuthorized,
            ScanCompleteness::Failed,
            "2026-12-20T11:00:00Z",
        ),
        // display_name: single observation -> Added
        make_obs(
            acc_id,
            "display_name",
            Some(r#""Alice""#),
            ObservationState::ObservedPresent,
            ScanCompleteness::Complete,
            "2026-12-20T10:00:00Z",
        ),
    ];

    let diffs = compute_account_field_diffs(&observations);
    assert_eq!(diffs.len(), 5);

    let bio = diffs.iter().find(|d| d.field_name == "bio").unwrap();
    assert_eq!(bio.change_kind, FieldChangeKind::Changed);
    assert_eq!(bio.previous_value_json.as_deref(), Some(r#""Initial bio""#));
    assert_eq!(bio.current_value_json.as_deref(), Some(r#""Updated bio""#));

    let loc = diffs.iter().find(|d| d.field_name == "location").unwrap();
    assert_eq!(loc.change_kind, FieldChangeKind::Unknown);
    assert_eq!(loc.previous_value_json.as_deref(), Some(r#""Riyadh""#));

    let web = diffs.iter().find(|d| d.field_name == "website").unwrap();
    assert_eq!(web.change_kind, FieldChangeKind::RemovedAfterCompleteCheck);
    assert_eq!(
        web.previous_value_json.as_deref(),
        Some(r#""https://example.com""#)
    );

    let followers = diffs
        .iter()
        .find(|d| d.field_name == "followers_count")
        .unwrap();
    assert_eq!(followers.change_kind, FieldChangeKind::Unavailable);

    let dname = diffs
        .iter()
        .find(|d| d.field_name == "display_name")
        .unwrap();
    assert_eq!(dname.change_kind, FieldChangeKind::Added);
}

#[test]
fn relationship_diff_distinguishes_complete_removal_from_partial_unknown() {
    let rel_id = "rel-1";
    let obs_partial = vec![
        RelationshipObservation {
            id: new_id(),
            relationship_id: rel_id.to_string(),
            run_id: None,
            source: "manual_user_import".to_string(),
            authorization_scope: "user_supplied_import".to_string(),
            observation_state: ObservationState::ObservedPresent,
            scan_completeness: ScanCompleteness::Complete,
            observed_at: "2026-12-20T10:00:00Z".to_string(),
            created_at: "2026-12-20T10:00:00Z".to_string(),
        },
        RelationshipObservation {
            id: new_id(),
            relationship_id: rel_id.to_string(),
            run_id: None,
            source: "manual_user_import".to_string(),
            authorization_scope: "user_supplied_import".to_string(),
            observation_state: ObservationState::ObservedAbsentCompleteScan,
            scan_completeness: ScanCompleteness::Partial,
            observed_at: "2026-12-20T11:00:00Z".to_string(),
            created_at: "2026-12-20T11:00:00Z".to_string(),
        },
    ];
    let diff_partial = compute_relationship_diff(rel_id, &obs_partial).unwrap();
    assert_eq!(diff_partial.change_kind, FieldChangeKind::Unknown);

    let mut obs_complete = obs_partial;
    obs_complete[1].scan_completeness = ScanCompleteness::Complete;
    let diff_complete = compute_relationship_diff(rel_id, &obs_complete).unwrap();
    assert_eq!(
        diff_complete.change_kind,
        FieldChangeKind::RemovedAfterCompleteCheck
    );
}

#[test]
fn evidence_hash_timeline_and_versioned_export_with_audit_trail() {
    let db = Database::open_in_memory().unwrap();
    let now1 = "2026-12-20T10:00:00Z";
    let now2 = "2026-12-20T11:00:00Z";

    let inv_id = new_id();
    db.create_investigation(&Investigation {
        id: inv_id.clone(),
        title: "History Case".to_string(),
        description: Some("Phase 5 test".to_string()),
        status: InvestigationStatus::Active,
        retention_days: Some(30),
        created_at: now1.to_string(),
        updated_at: now1.to_string(),
    })
    .unwrap();

    let snap = SnapshotService::create_snapshot(
        &db,
        &inv_id,
        None,
        "manual_user_import",
        r#"{"accounts":2}"#,
        now1,
    )
    .unwrap();

    let raw_bytes = br#"{"profile":"example"}"#;
    let ev = EvidenceService::record_authorized_evidence(
        &db,
        &inv_id,
        Some(snap.id),
        "profile_json",
        raw_bytes,
        Some("manual_import://profile.json".to_string()),
        Some("Provided by owner".to_string()),
        now2,
        "owner",
        now2,
    )
    .unwrap();

    assert!(ev.content_hash.starts_with("sha256:"));
    assert!(verify_evidence_integrity(&ev, raw_bytes));
    assert!(!verify_evidence_integrity(&ev, b"tampered"));

    let timeline = SnapshotService::build_investigation_timeline(&db, &inv_id).unwrap();
    assert_eq!(timeline.len(), 2);
    // Newest first
    assert_eq!(timeline[0].entry_type, "evidence");
    assert_eq!(timeline[0].timestamp, now2);
    assert_eq!(timeline[0].source, "manual_import://profile.json");
    assert_eq!(timeline[1].entry_type, "snapshot");
    assert_eq!(timeline[1].timestamp, now1);

    let export =
        EvidenceService::build_investigation_export(&db, &inv_id, "owner", now2).unwrap();
    assert_eq!(export.schema_version, EXPORT_SCHEMA_VERSION);
    assert!(!export.sensitive_data_warning_en.is_empty());
    assert!(!export.sensitive_data_warning_ar.is_empty());
    assert!(export.content_checksum.starts_with("sha256:"));
    assert_eq!(export.snapshots.len(), 1);
    assert_eq!(export.evidence_items.len(), 1);

    let audits = db.list_audit_events(10).unwrap();
    assert_eq!(audits.len(), 2);
    assert!(audits.iter().any(|a| a.action == "export_investigation"));
    assert!(audits.iter().any(|a| a.action == "record_evidence"));
}
