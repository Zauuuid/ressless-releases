use std::time::Instant;

use desktop_lib::domain::{
    Account, AccountRepository, EvidenceItem, Investigation, InvestigationRepository,
    InvestigationStatus, Relationship, RelationshipDirection, RelationshipRepository, Snapshot,
    SnapshotEvidenceRepository,
};
use desktop_lib::infrastructure::database::Database;
use desktop_lib::infrastructure::storage_manager::{
    StorageLayout, compact_database_explicit, create_verified_backup, get_storage_usage,
    restore_verified_backup, write_compressed_export,
};

#[test]
fn deterministic_storage_and_backup_benchmarks() {
    for &account_count in &[1_000_usize, 5_000_usize] {
        let dir = tempfile::tempdir().unwrap();
        let layout = StorageLayout::from_data_dir(dir.path()).unwrap();
        let db = Database::open(&layout.db_path).unwrap();

        let inv_id = format!("bench-inv-{account_count}");
        db.create_investigation(&Investigation {
            id: inv_id.clone(),
            title: format!("Benchmark {account_count}"),
            description: None,
            status: InvestigationStatus::Active,
            retention_days: Some(30),
            created_at: "2026-12-20T00:00:00Z".to_string(),
            updated_at: "2026-12-20T00:00:00Z".to_string(),
        })
        .unwrap();

        for idx in 0..account_count {
            let acc_id = format!("acc-{idx}");
            db.upsert_account(&Account {
                id: acc_id.clone(),
                platform: "instagram".to_string(),
                platform_account_id: Some(format!("{idx}")),
                canonical_key: format!("instagram:id:{idx}"),
                primary_handle: Some(format!("bench_user_{idx}")),
                display_name: Some(format!("Bench User {idx}")),
                created_at: "2026-12-20T00:00:00Z".to_string(),
                updated_at: "2026-12-20T00:00:00Z".to_string(),
            })
            .unwrap();

            if idx > 0 {
                db.upsert_relationship(&Relationship {
                    id: format!("rel-{idx}"),
                    canonical_key: format!("rel:0->{idx}"),
                    source_account_id: "acc-0".to_string(),
                    target_account_id: acc_id,
                    relationship_type: "following".to_string(),
                    direction: RelationshipDirection::Directed,
                    first_seen_at: "2026-12-20T00:00:00Z".to_string(),
                    last_seen_at: Some("2026-12-20T00:00:00Z".to_string()),
                    last_checked_at: Some("2026-12-20T00:00:00Z".to_string()),
                    created_at: "2026-12-20T00:00:00Z".to_string(),
                })
                .unwrap();
            }
        }

        db.create_snapshot(&Snapshot {
            id: format!("snap-{account_count}"),
            investigation_id: inv_id.clone(),
            run_id: None,
            schema_version: "1.0.0".to_string(),
            source_reference: "synthetic_benchmark".to_string(),
            summary_json: format!("{{\"accounts\":{account_count}}}"),
            created_at: "2026-12-20T00:01:00Z".to_string(),
        })
        .unwrap();

        db.add_evidence_item(&EvidenceItem {
            id: format!("ev-{account_count}"),
            investigation_id: inv_id.clone(),
            snapshot_id: Some(format!("snap-{account_count}")),
            item_type: "profile_observation".to_string(),
            content_hash: "sha256:bench".to_string(),
            source_uri: Some("synthetic://bench".to_string()),
            custody_notes: None,
            observed_at: "2026-12-20T00:02:00Z".to_string(),
            created_at: "2026-12-20T00:02:00Z".to_string(),
        })
        .unwrap();

        let t0 = Instant::now();
        let usage = get_storage_usage(&db, &layout).unwrap();
        let usage_ms = t0.elapsed().as_secs_f64() * 1000.0;

        let t1 = Instant::now();
        let backup = create_verified_backup(&db, &layout, "bench").unwrap();
        let backup_ms = t1.elapsed().as_secs_f64() * 1000.0;

        let t2 = Instant::now();
        let _restored = restore_verified_backup(&db, &layout, &backup.file_name, "bench").unwrap();
        let restore_ms = t2.elapsed().as_secs_f64() * 1000.0;

        let t3 = Instant::now();
        let compact =
            compact_database_explicit(&db, &layout, "bench", Some(512 * 1024 * 1024)).unwrap();
        let compact_ms = t3.elapsed().as_secs_f64() * 1000.0;

        let t4 = Instant::now();
        let export = write_compressed_export(&db, &layout, &inv_id, "bench").unwrap();
        let export_ms = t4.elapsed().as_secs_f64() * 1000.0;

        println!(
            "BENCH accounts={account_count} db_bytes={} usage_ms={usage_ms:.2} backup_ms={backup_ms:.2} restore_ms={restore_ms:.2} compact_ms={compact_ms:.2} after_bytes={} export_ms={export_ms:.2} gz_bytes={}",
            usage.canonical_db_bytes, compact.after_bytes, export.compressed_bytes
        );

        assert!(usage.integrity_ok);
        assert!(compact.integrity_verified);
        assert!(export.compressed_bytes < export.uncompressed_bytes);
    }
}
