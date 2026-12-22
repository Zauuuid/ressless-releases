use desktop_lib::domain::discovery::FixedClock;
use desktop_lib::domain::entities::{Account, Investigation, InvestigationStatus};
use desktop_lib::domain::layers::{
    AccountAnnotation, AccountIntelligenceService, BidirectionalLayersEngine, InvestigationBudget,
    InvestigationMode, InvestigationSide, OfficialExportFileInput,
};
use desktop_lib::domain::repositories::{AccountRepository, InvestigationRepository};
use desktop_lib::domain::{canonical_account_key, new_id};
use desktop_lib::infrastructure::database::Database;
use desktop_lib::infrastructure::layers_service::{
    build_layers_dashboard, ingest_official_export_into_layers,
};

#[test]
fn l4_commands_initialize_ingest_export_dashboard_and_dossier() {
    let db = Database::open_in_memory().expect("open db");
    let now = "2026-12-20T12:00:00Z";
    db.create_investigation(&Investigation {
        id: "inv-l4".to_string(),
        title: "L4 Command Test".to_string(),
        description: None,
        status: InvestigationStatus::Active,
        retention_days: None,
        created_at: now.to_string(),
        updated_at: now.to_string(),
    })
    .unwrap();

    let target = db
        .upsert_account(&Account {
            id: new_id(),
            platform: "instagram".to_string(),
            platform_account_id: None,
            canonical_key: canonical_account_key("instagram", None, Some("target_l4")).unwrap(),
            primary_handle: Some("target_l4".to_string()),
            display_name: Some("Target L4".to_string()),
            created_at: now.to_string(),
            updated_at: now.to_string(),
        })
        .unwrap();

    let investigator = db
        .upsert_account(&Account {
            id: new_id(),
            platform: "instagram".to_string(),
            platform_account_id: None,
            canonical_key: canonical_account_key("instagram", None, Some("inv_l4")).unwrap(),
            primary_handle: Some("inv_l4".to_string()),
            display_name: Some("Investigator L4".to_string()),
            created_at: now.to_string(),
            updated_at: now.to_string(),
        })
        .unwrap();

    let clock = FixedClock::new(now);
    let engine = BidirectionalLayersEngine::new(&db, &clock, 30 * 24 * 3600);
    let budget = InvestigationBudget {
        investigation_id: "inv-l4".to_string(),
        max_target_depth: 3,
        max_investigator_depth: 3,
        max_accounts: 200,
        max_expansions: 50,
        max_requests: 100,
        desired_path_count: 3,
        stop_on_first_path: false,
        mode: InvestigationMode::Assisted,
        updated_at: now.to_string(),
    };
    engine
        .initialize_investigation("inv-l4", &target.id, &investigator.id, &budget)
        .unwrap();

    // Ingest Instagram following.json for target -> shared_bridge
    let target_files = vec![OfficialExportFileInput {
        file_name: "following.json".to_string(),
        content: r#"{"relationships_following":[{"string_list_data":[{"value":"shared_bridge","timestamp":1766200000}]}]}"#.to_string(),
    }];
    let sum1 = ingest_official_export_into_layers(
        &db,
        "inv-l4",
        "instagram",
        &target.id,
        InvestigationSide::Target,
        &target_files,
        now,
        30 * 24 * 3600,
    )
    .unwrap();
    assert_eq!(sum1.records_ingested, 1);

    // Ingest Instagram followers_1.json for investigator -> shared_bridge follows inv_l4
    let inv_files = vec![OfficialExportFileInput {
        file_name: "followers_1.json".to_string(),
        content: r#"[{"string_list_data":[{"value":"shared_bridge","timestamp":1766200000}]}]"#
            .to_string(),
    }];
    let sum2 = ingest_official_export_into_layers(
        &db,
        "inv-l4",
        "instagram",
        &investigator.id,
        InvestigationSide::Investigator,
        &inv_files,
        now,
        30 * 24 * 3600,
    )
    .unwrap();
    assert_eq!(sum2.records_ingested, 1);
    assert_eq!(sum2.new_directed_paths, 1);

    let dash = build_layers_dashboard(&db, "inv-l4", now).unwrap();
    assert_eq!(dash.total_discovered_accounts, 3);
    assert_eq!(dash.directed_paths.len(), 1);
    assert_eq!(dash.directed_paths[0].hop_count, 2);

    let bridge = db
        .get_account_by_canonical_key(
            &canonical_account_key("instagram", None, Some("shared_bridge")).unwrap(),
        )
        .unwrap()
        .unwrap();

    db.upsert_account_annotation(&AccountAnnotation {
        id: new_id(),
        investigation_id: "inv-l4".to_string(),
        account_id: bridge.id.clone(),
        note: Some("Verified bridge".to_string()),
        tags: vec!["bridge".to_string()],
        user_priority: 1,
        is_excluded: false,
        updated_at: now.to_string(),
    })
    .unwrap();

    let dossier = AccountIntelligenceService::build_account_dossier(
        &db,
        "inv-l4",
        &bridge.id,
        30 * 24 * 3600,
        now,
    )
    .unwrap();
    assert_eq!(dossier.connecting_paths.len(), 2);
    assert_eq!(
        dossier.annotation.as_ref().and_then(|a| a.note.as_deref()),
        Some("Verified bridge")
    );
}
