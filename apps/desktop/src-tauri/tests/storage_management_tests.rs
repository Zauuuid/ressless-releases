use std::fs;
use std::io::Read;

use flate2::read::GzDecoder;

use desktop_lib::domain::{
    Account, AccountRepository, DomainError, EvidenceItem, Investigation, InvestigationRepository,
    InvestigationStatus, Snapshot, SnapshotEvidenceRepository, Subject, SubjectRepository,
};
use desktop_lib::infrastructure::database::Database;
use desktop_lib::infrastructure::storage_manager::{
    CleanupScope, StorageLayout, cleanup_storage, compact_database_explicit,
    create_verified_backup, get_storage_usage, list_backups, restore_verified_backup,
    write_compressed_export,
};

fn seed_canonical_data(db: &Database, inv_id: &str) {
    db.create_investigation(&Investigation {
        id: inv_id.to_string(),
        title: "Phase 7 Storage Case".to_string(),
        description: Some("Canonical knowledge integrity test".to_string()),
        status: InvestigationStatus::Active,
        retention_days: Some(30),
        created_at: "2026-12-20T10:00:00Z".to_string(),
        updated_at: "2026-12-20T10:00:00Z".to_string(),
    })
    .unwrap();

    db.create_subject(&Subject {
        id: format!("subj-{inv_id}"),
        investigation_id: inv_id.to_string(),
        display_label: "Synthetic Subject".to_string(),
        notes: None,
        created_at: "2026-12-20T10:01:00Z".to_string(),
        updated_at: "2026-12-20T10:01:00Z".to_string(),
    })
    .unwrap();

    db.upsert_account(&Account {
        id: format!("acc-{inv_id}"),
        platform: "instagram".to_string(),
        platform_account_id: Some("7001".to_string()),
        canonical_key: "instagram:id:7001".to_string(),
        primary_handle: Some("phase7_synth".to_string()),
        display_name: Some("Phase 7 Synth".to_string()),
        created_at: "2026-12-20T10:02:00Z".to_string(),
        updated_at: "2026-12-20T10:02:00Z".to_string(),
    })
    .unwrap();

    db.create_snapshot(&Snapshot {
        id: format!("snap-{inv_id}"),
        investigation_id: inv_id.to_string(),
        run_id: None,
        schema_version: "1.0.0".to_string(),
        source_reference: "manual_user_import".to_string(),
        summary_json: "{\"accounts\":1}".to_string(),
        created_at: "2026-12-20T10:03:00Z".to_string(),
    })
    .unwrap();

    db.add_evidence_item(&EvidenceItem {
        id: format!("ev-{inv_id}"),
        investigation_id: inv_id.to_string(),
        snapshot_id: Some(format!("snap-{inv_id}")),
        item_type: "profile_observation".to_string(),
        content_hash: "sha256:abc123".to_string(),
        source_uri: Some("manual://synthetic".to_string()),
        custody_notes: Some("Synthetic evidence".to_string()),
        observed_at: "2026-12-20T10:04:00Z".to_string(),
        created_at: "2026-12-20T10:04:00Z".to_string(),
    })
    .unwrap();
}

#[test]
fn cleanup_never_deletes_canonical_knowledge_or_evidence() {
    let dir = tempfile::tempdir().unwrap();
    let layout = StorageLayout::from_data_dir(dir.path()).unwrap();
    let db = Database::open(&layout.db_path).unwrap();
    seed_canonical_data(&db, "inv-clean-1");

    // Write disposable cache files
    fs::write(layout.cache_dir.join("tmp-1.bin"), vec![1_u8; 4096]).unwrap();
    fs::write(layout.cache_dir.join("tmp-2.bin"), vec![2_u8; 2048]).unwrap();

    let before = get_storage_usage(&db, &layout).unwrap();
    assert_eq!(before.cache_bytes, 6144);
    assert_eq!(before.investigations_count, 1);
    assert_eq!(before.evidence_items_count, 1);

    let result = cleanup_storage(&db, &layout, CleanupScope::DisposableCacheOnly, "test_user")
        .unwrap();
    assert!(result.canonical_untouched);
    assert_eq!(result.files_removed, 2);
    assert_eq!(result.bytes_freed, 6144);

    let after = get_storage_usage(&db, &layout).unwrap();
    assert_eq!(after.cache_bytes, 0);
    assert_eq!(after.investigations_count, 1);
    assert_eq!(after.subjects_count, 1);
    assert_eq!(after.accounts_count, 1);
    assert_eq!(after.snapshots_count, 1);
    assert_eq!(after.evidence_items_count, 1);
}

#[test]
fn backup_and_restore_integrity_recovers_canonical_data() {
    let dir = tempfile::tempdir().unwrap();
    let layout = StorageLayout::from_data_dir(dir.path()).unwrap();
    let db = Database::open(&layout.db_path).unwrap();
    seed_canonical_data(&db, "inv-bkp-1");

    let backup = create_verified_backup(&db, &layout, "test_user").unwrap();
    assert!(backup.integrity_verified);
    assert!(backup.sha256.starts_with("sha256:"));
    assert_eq!(list_backups(&layout).unwrap().len(), 1);

    // Explicitly delete the investigation, then restore from verified backup
    let deleted = db
        .delete_investigation_explicit("inv-bkp-1", "test_user", "test_recovery")
        .unwrap();
    assert!(deleted);
    assert!(db.get_investigation("inv-bkp-1").unwrap().is_none());

    let restored = restore_verified_backup(&db, &layout, &backup.file_name, "test_user").unwrap();
    assert!(restored.integrity_verified);
    assert!(db.get_investigation("inv-bkp-1").unwrap().is_some());
    assert_eq!(db.list_evidence_items("inv-bkp-1").unwrap().len(), 1);
}

#[test]
fn tampered_or_corrupt_backup_is_rejected_without_altering_live_db() {
    let dir = tempfile::tempdir().unwrap();
    let layout = StorageLayout::from_data_dir(dir.path()).unwrap();
    let db = Database::open(&layout.db_path).unwrap();
    seed_canonical_data(&db, "inv-tamper-1");

    let backup = create_verified_backup(&db, &layout, "test_user").unwrap();
    // Corrupt the backup file bytes
    fs::write(layout.backups_dir.join(&backup.file_name), b"not-a-sqlite-db").unwrap();

    let err = restore_verified_backup(&db, &layout, &backup.file_name, "test_user").unwrap_err();
    assert!(matches!(err, DomainError::IntegrityCheckFailed));
    assert!(db.get_investigation("inv-tamper-1").unwrap().is_some());

    // Path traversal must also be rejected
    let traversal = restore_verified_backup(&db, &layout, "../evil.sqlite", "test_user").unwrap_err();
    assert!(matches!(traversal, DomainError::InvalidInput { .. }));
}

#[test]
fn explicit_compaction_creates_backup_reclaims_space_and_enforces_preflight() {
    let dir = tempfile::tempdir().unwrap();
    let layout = StorageLayout::from_data_dir(dir.path()).unwrap();
    let db = Database::open(&layout.db_path).unwrap();
    seed_canonical_data(&db, "inv-compact-1");

    // Preflight must reject compaction when available free space is insufficient
    let preflight_err = compact_database_explicit(&db, &layout, "test_user", Some(1024)).unwrap_err();
    assert!(matches!(preflight_err, DomainError::StorageFailure));

    // With sufficient free space, compaction creates a verified pre-backup and succeeds
    let res = compact_database_explicit(&db, &layout, "test_user", Some(256 * 1024 * 1024)).unwrap();
    assert!(res.integrity_verified);
    assert!(!res.backup_file_name.is_empty());
    assert!(layout.backups_dir.join(&res.backup_file_name).exists());
}

#[test]
fn compressed_export_writes_valid_gzip_and_reduces_size() {
    let dir = tempfile::tempdir().unwrap();
    let layout = StorageLayout::from_data_dir(dir.path()).unwrap();
    let db = Database::open(&layout.db_path).unwrap();
    seed_canonical_data(&db, "inv-gz-1");

    let exported = write_compressed_export(&db, &layout, "inv-gz-1", "test_user").unwrap();
    assert!(exported.compressed_bytes > 0);
    assert!(exported.compressed_bytes < exported.uncompressed_bytes);
    assert!(exported.sha256.starts_with("sha256:"));

    let gz_bytes = fs::read(&exported.path).unwrap();
    let mut decoder = GzDecoder::new(&gz_bytes[..]);
    let mut json_out = String::new();
    decoder.read_to_string(&mut json_out).unwrap();
    assert!(json_out.contains("inv-gz-1"));
    assert!(json_out.contains("1.0.0"));
}
