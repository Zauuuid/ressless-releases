use desktop_lib::domain::*;
use desktop_lib::infrastructure::connectors::{
    ExportAdapter, ExportFileInput, InstagramExportAdapter, TikTokExportAdapter,
};
use desktop_lib::infrastructure::database::Database;
use desktop_lib::infrastructure::database::migrations::{migrations, rollback_to_version_safe};
use desktop_lib::infrastructure::storage_manager::StorageLayout;
use rusqlite::{Connection, params};
use tempfile::TempDir;

#[test]
fn l1_migration_v1_to_v2_preserves_existing_data_and_uses_indexes() {
    let dir = TempDir::new().expect("temp dir");
    let db_path = dir.path().join("upgrade_v1_v2.sqlite");

    // 1. Seed a v1 database using only migration 1
    {
        let conn = Connection::open(&db_path).expect("open sqlite");
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        let v1_sql = include_str!("../migrations/0001_initial_schema.sql");
        conn.execute_batch(v1_sql).unwrap();
        conn.pragma_update(None, "user_version", 1_i64).unwrap();

        conn.execute(
            "INSERT INTO investigations (id, title, status, created_at, updated_at) VALUES (?1, ?2, 'active', ?3, ?3)",
            params!["inv-v1", "Pre-Migration Case", "2026-12-20T10:00:00Z"],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO accounts (id, platform, canonical_key, primary_handle, created_at, updated_at) VALUES (?1, 'instagram', ?2, ?3, ?4, ?4)",
            params!["acc-v1", "instagram:handle:legacy_user", "legacy_user", "2026-12-20T10:00:00Z"],
        )
        .unwrap();
    }

    // 2. Open via Database::open -> upgrades to latest schema (v4) automatically
    let db = Database::open(&db_path).expect("upgrade to v4");
    assert_eq!(db.schema_version().unwrap(), 4);
    db.verify_integrity().unwrap();

    // Existing v1 data preserved
    let inv = db.get_investigation("inv-v1").unwrap().expect("v1 case preserved");
    assert_eq!(inv.title, "Pre-Migration Case");
    let acc = db.get_account("acc-v1").unwrap().expect("v1 account preserved");
    assert_eq!(acc.primary_handle.as_deref(), Some("legacy_user"));

    // Verify new v2 indexes are used by EXPLAIN QUERY PLAN
    let plan_sides: String = {
        let conn = Connection::open(&db_path).unwrap();
        conn.query_row(
            "EXPLAIN QUERY PLAN SELECT account_id FROM investigation_account_sides WHERE investigation_id = 'inv-v1' AND side = 'target' AND expansion_status = 'discovered' ORDER BY analytical_score DESC",
            [],
            |r| r.get::<_, String>(3),
        )
        .unwrap()
    };
    assert!(
        plan_sides.contains("idx_sides_inv_side_score"),
        "unexpected query plan: {plan_sides}"
    );

    let plan_prov: String = {
        let conn = Connection::open(&db_path).unwrap();
        conn.query_row(
            "EXPLAIN QUERY PLAN SELECT id FROM discovery_provenance WHERE investigation_id = 'inv-v1' AND account_id = 'acc-v1' AND side = 'target'",
            [],
            |r| r.get::<_, String>(3),
        )
        .unwrap()
    };
    assert!(
        plan_prov.contains("idx_provenance_inv_account"),
        "unexpected query plan: {plan_prov}"
    );
}

#[test]
fn l1_provenance_key_prevents_null_duplicates_and_cascade_preserves_canonical() {
    let db = Database::open_in_memory().expect("open v2");
    let now = now_utc_rfc3339().unwrap();

    let inv = Investigation {
        id: new_id(),
        title: "Provenance Case".to_string(),
        description: None,
        status: InvestigationStatus::Active,
        retention_days: Some(30),
        created_at: now.clone(),
        updated_at: now.clone(),
    };
    db.create_investigation(&inv).unwrap();

    let acc = db
        .upsert_account(&Account {
            id: new_id(),
            platform: "instagram".to_string(),
            platform_account_id: Some("55".to_string()),
            canonical_key: canonical_account_key("instagram", Some("55"), Some("root_55")).unwrap(),
            primary_handle: Some("root_55".to_string()),
            display_name: None,
            created_at: now.clone(),
            updated_at: now.clone(),
        })
        .unwrap();

    let dir = TempDir::new().unwrap();
    let file_db_path = dir.path().join("prov_null.sqlite");
    let file_db = Database::open(&file_db_path).unwrap();
    file_db.create_investigation(&inv).unwrap();
    file_db.upsert_account(&acc).unwrap();

    let raw_conn = Connection::open(&file_db_path).unwrap();
    raw_conn.pragma_update(None, "foreign_keys", "ON").unwrap();

    // Insert provenance with NULL parent_account_id and NULL relationship_id
    let prov_key = format!("{}|target|ROOT|SEED", acc.id);
    raw_conn
        .execute(
            "INSERT INTO discovery_provenance (id, investigation_id, provenance_key, account_id, side, parent_account_id, relationship_id, layer_depth, source, observed_at, created_at)
             VALUES ('p1', ?1, ?2, ?3, 'target', NULL, NULL, 0, 'seed', ?4, ?4)",
            params![inv.id, prov_key, acc.id, now],
        )
        .unwrap();

    // Duplicate insert with same provenance_key and NULLs MUST fail (NULL-safe UNIQUE!)
    let dup = raw_conn.execute(
        "INSERT INTO discovery_provenance (id, investigation_id, provenance_key, account_id, side, parent_account_id, relationship_id, layer_depth, source, observed_at, created_at)
         VALUES ('p2', ?1, ?2, ?3, 'target', NULL, NULL, 0, 'seed', ?4, ?4)",
        params![inv.id, prov_key, acc.id, now],
    );
    assert!(dup.is_err());

    // Insert into investigation_account_sides and account_annotations
    raw_conn
        .execute(
            "INSERT INTO investigation_account_sides (id, investigation_id, account_id, side, min_depth, expansion_status, analytical_score, discovered_at, updated_at)
             VALUES ('s1', ?1, ?2, 'target', 0, 'expanded', 0, ?3, ?3)",
            params![inv.id, acc.id, now],
        )
        .unwrap();
    raw_conn
        .execute(
            "INSERT INTO account_annotations (id, investigation_id, account_id, note, user_priority, updated_at)
             VALUES ('a1', ?1, ?2, 'Important seed', 1, ?3)",
            params![inv.id, acc.id, now],
        )
        .unwrap();
    drop(raw_conn);

    // Deleting investigation cascades v2 tables while preserving canonical account
    assert!(
        file_db
            .delete_investigation_explicit(&inv.id, "owner", "cleanup")
            .unwrap()
    );
    assert!(file_db.get_account(&acc.id).unwrap().is_some());

    let check_conn = Connection::open(&file_db_path).unwrap();
    let prov_count: i64 = check_conn
        .query_row("SELECT COUNT(*) FROM discovery_provenance", [], |r| r.get(0))
        .unwrap();
    let side_count: i64 = check_conn
        .query_row("SELECT COUNT(*) FROM investigation_account_sides", [], |r| r.get(0))
        .unwrap();
    assert_eq!(prov_count, 0);
    assert_eq!(side_count, 0);
}

#[test]
fn l1_safe_rollback_creates_verified_backup_before_downgrading() {
    migrations().validate().expect("migrations validate");

    let dir = TempDir::new().expect("temp dir");
    let layout = StorageLayout::from_data_dir(dir.path()).unwrap();
    let db = Database::open(&layout.db_path).unwrap();
    let now = now_utc_rfc3339().unwrap();

    db.create_investigation(&Investigation {
        id: "inv-rb".to_string(),
        title: "Rollback Preserved Case".to_string(),
        description: None,
        status: InvestigationStatus::Active,
        retention_days: Some(30),
        created_at: now.clone(),
        updated_at: now,
    })
    .unwrap();
    assert_eq!(db.schema_version().unwrap(), 4);

    // Rollback to v1 must create verified backup first and preserve v1 investigation
    let backup = rollback_to_version_safe(&db, &layout, 1, "owner").expect("safe rollback");
    assert!(backup.integrity_verified);
    assert!(backup.sha256.starts_with("sha256:"));
    assert_eq!(db.schema_version().unwrap(), 1);
    assert!(db.get_investigation("inv-rb").unwrap().is_some());
    drop(db);

    // Re-opening upgrades cleanly back to v4
    let db_reopened = Database::open(&layout.db_path).unwrap();
    assert_eq!(db_reopened.schema_version().unwrap(), 4);
    assert!(db_reopened.get_investigation("inv-rb").unwrap().is_some());
}

#[test]
fn l1_instagram_export_adapter_multi_file_variants_direction_and_partial() {
    let adapter = InstagramExportAdapter;

    // 1. Multi-file followers (legacy value + newer title) + following.json + duplicate across files
    let followers_1 = br#"[
      {
        "string_list_data": [
          { "value": "alice_ig", "timestamp": 1700000000 }
        ]
      },
      {
        "title": "Bob_NewSchema",
        "string_list_data": [
          { "timestamp": 1700000100 }
        ]
      }
    ]"#;
    let followers_2 = br#"{
      "relationships_followers": [
        { "string_list_data": [ { "value": "alice_ig", "timestamp": 1700000200 } ] },
        { "string_list_data": [ { "value": "carol_ig", "timestamp": 1700000300 } ] }
      ]
    }"#;
    let following = br#"{
      "relationships_following": [
        { "string_list_data": [ { "value": "dave_ig", "timestamp": 1700000400 } ] }
      ]
    }"#;

    let bundle = adapter
        .parse_export(
            "@owner_ig",
            Some("999"),
            &[
                ExportFileInput {
                    file_name: "followers_1.json".to_string(),
                    content: followers_1.to_vec(),
                },
                ExportFileInput {
                    file_name: "followers_2.json".to_string(),
                    content: followers_2.to_vec(),
                },
                ExportFileInput {
                    file_name: "following.json".to_string(),
                    content: following.to_vec(),
                },
            ],
            "2026-12-20T00:00:00Z",
        )
        .expect("parse multi-file IG export");

    assert!(!bundle.report.is_partial);
    assert_eq!(bundle.report.files_loaded.len(), 3);
    assert_eq!(bundle.report.duplicates_merged, 1); // alice_ig in followers_1 & followers_2
    assert_eq!(bundle.report.records_accepted, 4);

    // Direction check: alice_ig -> owner_ig (follower), owner_ig -> dave_ig (following)
    assert!(bundle.edges.iter().any(|e| {
        e.source_handle == "alice_ig"
            && e.target_handle == "owner_ig"
            && e.direction == RelationshipDirection::Directed
    }));
    assert!(bundle.edges.iter().any(|e| {
        e.source_handle == "owner_ig"
            && e.target_handle == "dave_ig"
            && e.direction == RelationshipDirection::Directed
    }));

    // 2. Missing following.json -> partial import warning without failing
    let partial = adapter
        .parse_export(
            "owner_ig",
            None,
            &[ExportFileInput {
                file_name: "followers_1.json".to_string(),
                content: followers_1.to_vec(),
            }],
            "2026-12-20T00:00:00Z",
        )
        .expect("partial IG export should succeed");
    assert!(partial.report.is_partial);
    assert_eq!(partial.report.missing_optional_files, vec!["following.json"]);

    // 3. Executable or corrupt JSON rejected cleanly
    assert!(
        adapter
            .parse_export(
                "owner_ig",
                None,
                &[ExportFileInput {
                    file_name: "malware.exe".to_string(),
                    content: b"MZ".to_vec(),
                }],
                "2026-12-20T00:00:00Z",
            )
            .is_err()
    );
}

#[test]
fn l1_tiktok_export_adapter_variants_dates_direction_and_partial() {
    let adapter = TikTokExportAdapter;

    let full_json = br#"{
      "Activity": {
        "Follower List": {
          "FansList": [
            { "Date": "2026-11-15 08:30:00", "UserName": "fan_one" },
            { "Date": "2026-11-16 09:00:00", "UserName": "fan_one" }
          ]
        },
        "Following List": {
          "Following": [
            { "Date": "2026-12-01 14:20:00", "UserName": "@creator_two" }
          ]
        }
      }
    }"#;

    let bundle = adapter
        .parse_export(
            "owner_tt",
            None,
            &[ExportFileInput {
                file_name: "user_data_tiktok.json".to_string(),
                content: full_json.to_vec(),
            }],
            "2026-12-20T00:00:00Z",
        )
        .expect("parse TikTok export");

    assert!(!bundle.report.is_partial);
    assert_eq!(bundle.report.duplicates_merged, 1);
    assert_eq!(bundle.report.records_accepted, 2);

    let fan_edge = bundle
        .edges
        .iter()
        .find(|e| e.source_handle == "fan_one" && e.target_handle == "owner_tt")
        .expect("fan -> owner edge");
    assert_eq!(fan_edge.observed_at, "2026-11-16T09:00:00Z");

    let following_edge = bundle
        .edges
        .iter()
        .find(|e| e.source_handle == "owner_tt" && e.target_handle == "creator_two")
        .expect("owner -> creator edge");
    assert_eq!(following_edge.observed_at, "2026-12-01T14:20:00Z");

    // Partial export (missing Following List)
    let partial_json = br#"{
      "Your Activity": {
        "Follower": {
          "FansList": [
            { "Date": "2026-10-01 00:00:00", "UserName": "fan_alt" }
          ]
        }
      }
    }"#;
    let partial = adapter
        .parse_export(
            "owner_tt",
            None,
            &[ExportFileInput {
                file_name: "user_data_tiktok.json".to_string(),
                content: partial_json.to_vec(),
            }],
            "2026-12-20T00:00:00Z",
        )
        .expect("partial TikTok export");
    assert!(partial.report.is_partial);
    assert_eq!(partial.edges.len(), 1);
}
