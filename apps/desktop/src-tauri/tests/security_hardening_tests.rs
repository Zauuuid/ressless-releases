use sha2::{Digest, Sha256};

use desktop_lib::domain::{
    Account, AccountRepository, AppSetting, AuditRepository, CollectionJob, CollectionJobState,
    DomainError, ExplorationMode, ExplorationRun, ExplorationRunRepository, ExplorationRunStatus,
    Investigation, InvestigationRepository, InvestigationStatus, JobRepository, SettingsRepository,
};
use desktop_lib::infrastructure::database::Database;
use desktop_lib::infrastructure::security::{
    InMemorySecretStore, MAX_IMPORT_BYTES, SecretStore, UpdateManifest, redact_sensitive_text,
    sanitize_csv_cell, validate_import_bytes, verify_update_artifact,
};

#[test]
fn secret_store_roundtrip_and_plaintext_settings_rejection() {
    let store = InMemorySecretStore::new();
    store.set_secret("connector_token", "tok_test_123").unwrap();
    assert_eq!(
        store.get_secret("connector_token").unwrap().as_deref(),
        Some("tok_test_123")
    );
    assert!(store.delete_secret("connector_token").unwrap());
    assert!(store.get_secret("connector_token").unwrap().is_none());

    // Invalid key names must be rejected
    assert!(matches!(
        store.set_secret("../bad key", "val"),
        Err(DomainError::InvalidInput { .. })
    ));

    // Plaintext secrets in app_settings must be rejected
    let db = Database::open_in_memory().unwrap();
    let err = db
        .set_setting(&AppSetting {
            key: "instagram_access_token".to_string(),
            value_json: "\"secret\"".to_string(),
            updated_at: "2026-12-20T10:00:00Z".to_string(),
        })
        .unwrap_err();
    assert!(matches!(err, DomainError::SecretNotAllowedInSettings));
}

#[test]
fn log_redaction_strips_tokens_cookies_and_passwords() {
    let raw = "Authorization: Bearer super_secret_jwt\nCookie: sessionid=xyz123\nsafe_metric=42\npassword=hunter2\n";
    let redacted = redact_sensitive_text(raw);
    assert!(!redacted.contains("super_secret_jwt"));
    assert!(!redacted.contains("xyz123"));
    assert!(!redacted.contains("hunter2"));
    assert!(redacted.contains("safe_metric=42"));
    assert!(redacted.contains("[REDACTED]"));
}

#[test]
fn defensive_import_validator_rejects_executables_oversize_binary_and_deep_json() {
    // Reject executable & script extensions
    for bad_name in ["payload.exe", "run.bat", "script.ps1", "evil.html", "x.svg"] {
        let err = validate_import_bytes(bad_name, b"hello").unwrap_err();
        assert!(matches!(err, DomainError::InvalidInput { .. }));
    }

    // Reject path traversal
    assert!(matches!(
        validate_import_bytes("../escape.json", b"{}"),
        Err(DomainError::InvalidInput { .. })
    ));

    // Reject binary NUL bytes
    assert!(matches!(
        validate_import_bytes("data.csv", b"a,b\n1,\x002"),
        Err(DomainError::InvalidInput { .. })
    ));

    // Reject oversized (> 5 MiB)
    let huge = vec![b'a'; MAX_IMPORT_BYTES + 1];
    assert!(matches!(
        validate_import_bytes("huge.csv", &huge),
        Err(DomainError::InvalidInput { .. })
    ));

    // Reject deeply nested JSON (> 32)
    let mut deep = String::new();
    for _ in 0..40 {
        deep.push('[');
    }
    deep.push('1');
    for _ in 0..40 {
        deep.push(']');
    }
    assert!(matches!(
        validate_import_bytes("deep.json", deep.as_bytes()),
        Err(DomainError::InvalidInput { .. })
    ));

    // Neutralize CSV formula injection cells
    assert_eq!(sanitize_csv_cell("=CMD|'/C calc'!A0"), "'=CMD|'/C calc'!A0");
    let summary = validate_import_bytes("safe.csv", b"handle,note\n@alice,=1+1\n").unwrap();
    assert_eq!(summary.format, "csv");
    assert_eq!(summary.formula_cells_neutralized, 2);
}

#[test]
fn retention_purge_and_audit_log_record_destructive_actions() {
    let db = Database::open_in_memory().unwrap();
    db.create_investigation(&Investigation {
        id: "inv-expired".to_string(),
        title: "Expired Investigation".to_string(),
        description: None,
        status: InvestigationStatus::PendingDeletion,
        retention_days: Some(7),
        created_at: "2026-01-01T00:00:00Z".to_string(),
        updated_at: "2026-01-01T00:00:00Z".to_string(),
    })
    .unwrap();

    let purged = db
        .purge_expired_investigations("2026-12-20T00:00:00Z", "local_user")
        .unwrap();
    assert_eq!(purged, 1);
    assert!(db.get_investigation("inv-expired").unwrap().is_none());

    let events = db.list_audit_events(10).unwrap();
    assert!(!events.is_empty());
}

#[test]
fn crash_safe_job_reclaim_recovers_interrupted_runs() {
    let db = Database::open_in_memory().unwrap();
    db.create_investigation(&Investigation {
        id: "inv-crash".to_string(),
        title: "Crash Recovery".to_string(),
        description: None,
        status: InvestigationStatus::Active,
        retention_days: Some(30),
        created_at: "2026-12-20T00:00:00Z".to_string(),
        updated_at: "2026-12-20T00:00:00Z".to_string(),
    })
    .unwrap();

    db.upsert_account(&Account {
        id: "acc-root".to_string(),
        platform: "instagram".to_string(),
        platform_account_id: Some("999".to_string()),
        canonical_key: "instagram:id:999".to_string(),
        primary_handle: Some("crash_root".to_string()),
        display_name: Some("Crash Root".to_string()),
        created_at: "2026-12-20T00:00:00Z".to_string(),
        updated_at: "2026-12-20T00:00:00Z".to_string(),
    })
    .unwrap();

    db.create_run(&ExplorationRun {
        id: "run-crash".to_string(),
        investigation_id: "inv-crash".to_string(),
        root_account_id: "acc-root".to_string(),
        mode: ExplorationMode::Refresh,
        max_depth: 2,
        max_accounts: 100,
        max_edges: 200,
        requested_fields_json: "[]".to_string(),
        budgets_json: "{}".to_string(),
        status: ExplorationRunStatus::Running,
        started_at: Some("2026-12-20T00:01:00Z".to_string()),
        ended_at: None,
        created_at: "2026-12-20T00:00:00Z".to_string(),
    })
    .unwrap();

    db.enqueue_job(&CollectionJob {
        id: "job-1".to_string(),
        run_id: "run-crash".to_string(),
        idempotency_key: "run-crash:acc-root".to_string(),
        job_type: "discover_edges".to_string(),
        payload_json: "{}".to_string(),
        state: CollectionJobState::Running,
        attempt_count: 1,
        max_attempts: 3,
        next_eligible_at: "2026-12-20T00:01:00Z".to_string(),
        last_error_code: None,
        created_at: "2026-12-20T00:01:00Z".to_string(),
        updated_at: "2026-12-20T00:01:00Z".to_string(),
    })
    .unwrap();

    let reclaimed = db
        .reclaim_running_jobs("run-crash", "2026-12-20T00:05:00Z")
        .unwrap();
    assert_eq!(reclaimed, 1);
    let queued = db
        .list_run_jobs_by_state("run-crash", &[CollectionJobState::Queued])
        .unwrap();
    assert_eq!(queued.len(), 1);
}

#[test]
fn update_manifest_verifier_rejects_tampered_hash_http_and_downgrade() {
    let artifact = b"ressless-0.2.0-installer-bytes";
    let mut hasher = Sha256::new();
    hasher.update(artifact);
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest.as_slice() {
        hex.push_str(&format!("{b:02x}"));
    }
    let valid_sha = format!("sha256:{hex}");

    // Valid HTTPS + newer SemVer + matching SHA-256 passes
    verify_update_artifact(
        &UpdateManifest {
            version: "0.2.0".to_string(),
            download_url: "https://github.com/example/ressless/releases/download/v0.2.0/setup.exe"
                .to_string(),
            sha256: valid_sha.clone(),
        },
        "0.1.0",
        artifact,
    )
    .unwrap();

    // HTTP URL rejected
    assert!(matches!(
        verify_update_artifact(
            &UpdateManifest {
                version: "0.2.0".to_string(),
                download_url: "http://example.com/setup.exe".to_string(),
                sha256: valid_sha.clone(),
            },
            "0.1.0",
            artifact,
        ),
        Err(DomainError::InvalidInput { .. })
    ));

    // Downgrade / equal version rejected
    assert!(matches!(
        verify_update_artifact(
            &UpdateManifest {
                version: "0.1.0".to_string(),
                download_url: "https://example.com/setup.exe".to_string(),
                sha256: valid_sha,
            },
            "0.1.0",
            artifact,
        ),
        Err(DomainError::InvalidInput { .. })
    ));

    // Tampered artifact / mismatched SHA-256 rejected
    assert!(matches!(
        verify_update_artifact(
            &UpdateManifest {
                version: "0.2.0".to_string(),
                download_url: "https://example.com/setup.exe".to_string(),
                sha256: "sha256:0000000000000000000000000000000000000000000000000000000000000000"
                    .to_string(),
            },
            "0.1.0",
            artifact,
        ),
        Err(DomainError::IntegrityCheckFailed)
    ));
}
