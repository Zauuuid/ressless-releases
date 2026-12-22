pub mod domain;
pub mod infrastructure;

use infrastructure::guest_guard;
use std::sync::Arc;

use serde::Serialize;
use tauri::{Emitter, Manager};

use domain::{
    Account, AccountRepository, AppSetting, AuditEvent, AuditRepository, DomainError,
    EvidenceItem, EvidenceService, Investigation, InvestigationExportEnvelope,
    InvestigationRepository, InvestigationStatus, LinkReviewStatus, SettingsRepository,
    SnapshotEvidenceRepository, SnapshotService, Subject, SubjectAccountLink, SubjectRepository,
    TimelineEntry, canonical_account_key, new_id, now_utc_rfc3339,
};
use domain::discovery::{DiscoveryControl, SystemClock};
use domain::layers::{
    AccountAnnotation, AccountIntelligenceDossier, AccountIntelligenceService,
    BidirectionalLayersEngine, GeneratedReportArtifact, InvestigationBudget, InvestigationMode,
    InvestigationSide, LayersDashboardDto, LayersReportService, OfficialExportFileInput,
    OfficialExportIngestSummary, ReportFormat, ScoredCandidate,
};
use infrastructure::connectors::{
    AccountProfileSnapshot, ApifyConnector, APIFY_RESULTS_PER_LIST, ApifyQuotaSnapshotDto, GithubReleaseDto,
    validate_release_download, GithubReleasesClient, HikerApiConnector, LamaTokConnector, LiveExpansionReportDto,
    PlatformAccountSearchResult, ProviderApiKeyStatusDto, PublicGuestConnector,
    RelationshipBucketsDto, build_relationship_buckets, delete_provider_key,
    get_provider_key_status, github_releases::UpdateProgressEvent, has_provider_key,
    require_provider_key, set_provider_key, validate_platform_handle,
};
use infrastructure::layers_service::{build_layers_dashboard, ingest_official_export_into_layers};
use infrastructure::database::{
    AccountMonitorDto, Database, MonitorCheckResultDto, ProviderRequestLogDto,
    ProviderUsageSummaryDto, compute_snapshot_diff,
};
use infrastructure::database::repositories::DiscoveredAccountRecord;
use infrastructure::discovery_runner::{
    DiscoveryJobManager, DiscoveryJobStatus, ProgressEmitter, StartDiscoveryInput,
};
use infrastructure::security::{
    ImportValidationSummary, OsSecretStore, SecretStore, validate_import_bytes,
};
use infrastructure::storage_manager::{
    BackupRecord, CleanupResult, CleanupScope, CompactionResult, CompressedExportResult,
    StorageLayout, StorageUsageReport, cleanup_storage as run_cleanup_storage,
    compact_database_explicit, create_verified_backup, get_storage_usage as read_storage_usage,
    list_backups as read_backups_list, restore_verified_backup, write_compressed_export,
};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppHealth {
    pub app_name: String,
    pub version: String,
    pub db_schema_version: i64,
    pub status: String,
}

pub fn build_app_health(db_schema_version: i64) -> AppHealth {
    AppHealth {
        app_name: "RessLess".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        db_schema_version,
        status: "ready".to_string(),
    }
}

#[tauri::command]
fn app_health(db: tauri::State<'_, Arc<Database>>) -> Result<AppHealth, String> {
    let schema_version = db.schema_version().map_err(|e| e.to_string())?;
    Ok(build_app_health(schema_version))
}

#[tauri::command]
fn get_investigation_timeline(
    investigation_id: String,
    db: tauri::State<'_, Arc<Database>>,
) -> Result<Vec<TimelineEntry>, String> {
    SnapshotService::build_investigation_timeline(db.as_ref(), &investigation_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_investigation_evidence(
    investigation_id: String,
    db: tauri::State<'_, Arc<Database>>,
) -> Result<Vec<EvidenceItem>, String> {
    db.list_evidence_items(&investigation_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn export_investigation_bundle(
    investigation_id: String,
    db: tauri::State<'_, Arc<Database>>,
) -> Result<InvestigationExportEnvelope, String> {
    let now = now_utc_rfc3339().map_err(|e| e.to_string())?;
    EvidenceService::build_investigation_export(db.as_ref(), &investigation_id, "local_user", &now)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_investigations(db: tauri::State<'_, Arc<Database>>) -> Result<Vec<Investigation>, String> {
    db.list_investigations().map_err(|e| e.to_string())
}

#[tauri::command]
fn create_investigation(
    title: String,
    description: Option<String>,
    retention_days: Option<i64>,
    db: tauri::State<'_, Arc<Database>>,
) -> Result<Investigation, String> {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return Err("investigation title must not be empty".to_string());
    }
    let now = now_utc_rfc3339().map_err(|e| e.to_string())?;
    let inv = Investigation {
        id: new_id(),
        title: trimmed.to_string(),
        description: description.map(|d| d.trim().to_string()).filter(|d| !d.is_empty()),
        status: InvestigationStatus::Active,
        retention_days,
        created_at: now.clone(),
        updated_at: now,
    };
    db.create_investigation(&inv).map_err(|e| e.to_string())?;
    Ok(inv)
}

#[tauri::command]
fn delete_investigation(
    investigation_id: String,
    reason: String,
    db: tauri::State<'_, Arc<Database>>,
) -> Result<bool, String> {
    db.delete_investigation_explicit(&investigation_id, "local_user", &reason)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_subjects(
    investigation_id: String,
    db: tauri::State<'_, Arc<Database>>,
) -> Result<Vec<Subject>, String> {
    db.list_subjects_for_investigation(&investigation_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn create_subject(
    investigation_id: String,
    display_label: String,
    notes: Option<String>,
    db: tauri::State<'_, Arc<Database>>,
) -> Result<Subject, String> {
    let trimmed = display_label.trim();
    if trimmed.is_empty() {
        return Err("subject display label must not be empty".to_string());
    }
    let now = now_utc_rfc3339().map_err(|e| e.to_string())?;
    let subject = Subject {
        id: new_id(),
        investigation_id,
        display_label: trimmed.to_string(),
        notes: notes.map(|n| n.trim().to_string()).filter(|n| !n.is_empty()),
        created_at: now.clone(),
        updated_at: now,
    };
    db.create_subject(&subject).map_err(|e| e.to_string())?;
    Ok(subject)
}

#[tauri::command]
fn add_account(
    investigation_id: String,
    subject_id: Option<String>,
    platform: String,
    platform_account_id: Option<String>,
    primary_handle: Option<String>,
    display_name: Option<String>,
    db: tauri::State<'_, Arc<Database>>,
) -> Result<Account, String> {
    let canonical_key = canonical_account_key(
        &platform,
        platform_account_id.as_deref(),
        primary_handle.as_deref(),
    )
    .map_err(|e| e.to_string())?;
    let now = now_utc_rfc3339().map_err(|e| e.to_string())?;
    let account = Account {
        id: new_id(),
        platform: platform.trim().to_ascii_lowercase(),
        platform_account_id: platform_account_id
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        canonical_key,
        primary_handle: primary_handle
            .map(|s| s.trim().trim_start_matches('@').to_string())
            .filter(|s| !s.is_empty()),
        display_name: display_name
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        created_at: now.clone(),
        updated_at: now.clone(),
    };
    let existing = db
        .find_account(
            &account.canonical_key,
            &account.platform,
            account.platform_account_id.as_deref(),
            account.primary_handle.as_deref(),
        )
        .map_err(|e| e.to_string())?;
    let account = match existing {
        Some(found) => Account {
            canonical_key: found.canonical_key,
            ..account
        },
        None => account,
    };
    let saved = db.upsert_account(&account).map_err(|e| e.to_string())?;

    let target_subject_id = if let Some(sid) = subject_id.filter(|s| !s.trim().is_empty()) {
        sid
    } else {
        let existing_subjects = db
            .list_subjects_for_investigation(&investigation_id)
            .map_err(|e| e.to_string())?;
        if let Some(first) = existing_subjects.first() {
            first.id.clone()
        } else {
            let default_subj = Subject {
                id: new_id(),
                investigation_id: investigation_id.clone(),
                display_label: "Primary Subject".to_string(),
                notes: None,
                created_at: now.clone(),
                updated_at: now.clone(),
            };
            db.create_subject(&default_subj).map_err(|e| e.to_string())?;
            default_subj.id
        }
    };

    match db.link_subject_account(&SubjectAccountLink {
        id: new_id(),
        subject_id: target_subject_id,
        account_id: saved.id.clone(),
        link_type: "primary".to_string(),
        confidence: "user_entered".to_string(),
        provenance: "manual_user_entry".to_string(),
        review_status: LinkReviewStatus::Confirmed,
        created_at: now.clone(),
        updated_at: now,
    }) {
        Ok(()) | Err(DomainError::Conflict) => {}
        Err(e) => return Err(e.to_string()),
    }

    Ok(saved)
}

#[tauri::command]
fn get_app_setting(
    key: String,
    db: tauri::State<'_, Arc<Database>>,
) -> Result<Option<AppSetting>, String> {
    db.get_setting(&key).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_app_setting(
    key: String,
    value_json: String,
    db: tauri::State<'_, Arc<Database>>,
) -> Result<(), String> {
    let now = now_utc_rfc3339().map_err(|e| e.to_string())?;
    db.set_setting(&AppSetting {
        key,
        value_json,
        updated_at: now,
    })
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_storage_usage(
    db: tauri::State<'_, Arc<Database>>,
    layout: tauri::State<'_, Arc<StorageLayout>>,
) -> Result<StorageUsageReport, String> {
    read_storage_usage(db.as_ref(), layout.as_ref()).map_err(|e| e.to_string())
}

#[tauri::command]
fn cleanup_storage(
    scope: CleanupScope,
    db: tauri::State<'_, Arc<Database>>,
    layout: tauri::State<'_, Arc<StorageLayout>>,
) -> Result<CleanupResult, String> {
    run_cleanup_storage(db.as_ref(), layout.as_ref(), scope, "local_user").map_err(|e| e.to_string())
}

#[tauri::command]
fn create_backup(
    db: tauri::State<'_, Arc<Database>>,
    layout: tauri::State<'_, Arc<StorageLayout>>,
) -> Result<BackupRecord, String> {
    create_verified_backup(db.as_ref(), layout.as_ref(), "local_user").map_err(|e| e.to_string())
}

#[tauri::command]
fn list_backups(layout: tauri::State<'_, Arc<StorageLayout>>) -> Result<Vec<BackupRecord>, String> {
    read_backups_list(layout.as_ref()).map_err(|e| e.to_string())
}

#[tauri::command]
fn restore_backup(
    backup_file_name: String,
    db: tauri::State<'_, Arc<Database>>,
    layout: tauri::State<'_, Arc<StorageLayout>>,
) -> Result<BackupRecord, String> {
    restore_verified_backup(db.as_ref(), layout.as_ref(), &backup_file_name, "local_user")
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn compact_database(
    db: tauri::State<'_, Arc<Database>>,
    layout: tauri::State<'_, Arc<StorageLayout>>,
) -> Result<CompactionResult, String> {
    compact_database_explicit(db.as_ref(), layout.as_ref(), "local_user", None)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn export_investigation_compressed(
    investigation_id: String,
    db: tauri::State<'_, Arc<Database>>,
    layout: tauri::State<'_, Arc<StorageLayout>>,
) -> Result<CompressedExportResult, String> {
    write_compressed_export(db.as_ref(), layout.as_ref(), &investigation_id, "local_user")
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_audit_events(
    limit: Option<usize>,
    db: tauri::State<'_, Arc<Database>>,
) -> Result<Vec<AuditEvent>, String> {
    db.list_audit_events(limit.unwrap_or(50).min(500))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_investigation_audit_events(
    investigation_id: String,
    limit: Option<usize>,
    db: tauri::State<'_, Arc<Database>>,
) -> Result<Vec<AuditEvent>, String> {
    db.list_audit_events_for_investigation(&investigation_id, limit.unwrap_or(50).min(500))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn create_followup_investigation(
    source_investigation_id: String,
    title: String,
    account_ids: Vec<String>,
    db: tauri::State<'_, Arc<Database>>,
) -> Result<Investigation, String> {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return Err("follow-up investigation title must not be empty".to_string());
    }
    if account_ids.is_empty() {
        return Err("select at least one account for follow-up investigation".to_string());
    }

    let now = now_utc_rfc3339().map_err(|e| e.to_string())?;
    let inv = Investigation {
        id: new_id(),
        title: trimmed.to_string(),
        description: Some(format!(
            "Follow-up investigation created from {source_investigation_id}"
        )),
        status: InvestigationStatus::Active,
        retention_days: Some(30),
        created_at: now.clone(),
        updated_at: now.clone(),
    };
    db.create_investigation(&inv).map_err(|e| e.to_string())?;

    let subj = Subject {
        id: new_id(),
        investigation_id: inv.id.clone(),
        display_label: "Follow-up Subject".to_string(),
        notes: Some(format!("Seeded from investigation {source_investigation_id}")),
        created_at: now.clone(),
        updated_at: now.clone(),
    };
    db.create_subject(&subj).map_err(|e| e.to_string())?;

    let mut linked_ids = Vec::new();
    for account_id in &account_ids {
        if db.get_account(account_id).map_err(|e| e.to_string())?.is_none() {
            continue;
        }
        match db.link_subject_account(&SubjectAccountLink {
            id: new_id(),
            subject_id: subj.id.clone(),
            account_id: account_id.clone(),
            link_type: "followup_seed".to_string(),
            confidence: "user_selected".to_string(),
            provenance: format!("copied_from_investigation:{source_investigation_id}"),
            review_status: LinkReviewStatus::Confirmed,
            created_at: now.clone(),
            updated_at: now.clone(),
        }) {
            Ok(()) | Err(DomainError::Conflict) => linked_ids.push(account_id.clone()),
            Err(e) => return Err(e.to_string()),
        }
    }

    db.record_audit_event(&AuditEvent {
        id: new_id(),
        actor: "local_user".to_string(),
        action: "create_followup_investigation".to_string(),
        target_type: "investigation".to_string(),
        target_id: inv.id.clone(),
        details_json: serde_json::json!({
            "sourceInvestigationId": source_investigation_id,
            "linkedAccountIds": linked_ids,
        })
        .to_string(),
        created_at: now,
    })
    .map_err(|e| e.to_string())?;

    Ok(inv)
}

#[tauri::command]
fn purge_expired_investigations(db: tauri::State<'_, Arc<Database>>) -> Result<usize, String> {
    let now = now_utc_rfc3339().map_err(|e| e.to_string())?;
    db.purge_expired_investigations(&now, "local_user")
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn validate_import_payload(
    file_name: String,
    content: String,
) -> Result<ImportValidationSummary, String> {
    validate_import_bytes(&file_name, content.as_bytes()).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_investigation_accounts(
    investigation_id: String,
    db: tauri::State<'_, Arc<Database>>,
) -> Result<Vec<Account>, String> {
    db.list_accounts_for_investigation(&investigation_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_discovered_accounts(
    investigation_id: String,
    db: tauri::State<'_, Arc<Database>>,
) -> Result<Vec<DiscoveredAccountRecord>, String> {
    db.list_discovered_accounts_for_investigation(&investigation_id)
        .map_err(|e| e.to_string())
}

fn make_progress_emitter(app: tauri::AppHandle) -> ProgressEmitter {
    Arc::new(move |status: &DiscoveryJobStatus| {
        let _ = app.emit("discovery-progress", status);
    })
}

#[tauri::command]
fn start_discovery_job(
    input: StartDiscoveryInput,
    app: tauri::AppHandle,
    db: tauri::State<'_, Arc<Database>>,
    jobs: tauri::State<'_, Arc<DiscoveryJobManager>>,
) -> Result<DiscoveryJobStatus, String> {
    jobs.start_job(
        Arc::clone(db.inner()),
        input,
        Some(make_progress_emitter(app)),
    )
}

#[tauri::command]
fn pause_discovery_job(
    investigation_id: String,
    db: tauri::State<'_, Arc<Database>>,
    jobs: tauri::State<'_, Arc<DiscoveryJobManager>>,
) -> Result<DiscoveryJobStatus, String> {
    jobs.pause_job(db.as_ref(), &investigation_id)
}

#[tauri::command]
fn resume_discovery_job(
    investigation_id: String,
    app: tauri::AppHandle,
    db: tauri::State<'_, Arc<Database>>,
    jobs: tauri::State<'_, Arc<DiscoveryJobManager>>,
) -> Result<DiscoveryJobStatus, String> {
    jobs.resume_job(
        Arc::clone(db.inner()),
        &investigation_id,
        Some(make_progress_emitter(app)),
    )
}

#[tauri::command]
fn cancel_discovery_job(
    investigation_id: String,
    db: tauri::State<'_, Arc<Database>>,
    jobs: tauri::State<'_, Arc<DiscoveryJobManager>>,
) -> Result<DiscoveryJobStatus, String> {
    jobs.cancel_job(db.as_ref(), &investigation_id)
}

#[tauri::command]
fn get_discovery_job_status(
    investigation_id: String,
    db: tauri::State<'_, Arc<Database>>,
    jobs: tauri::State<'_, Arc<DiscoveryJobManager>>,
) -> Result<DiscoveryJobStatus, String> {
    jobs.get_status(db.as_ref(), &investigation_id)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn layers_initialize_investigation(
    investigation_id: String,
    target_account_id: String,
    investigator_account_id: Option<String>,
    max_target_depth: i64,
    max_investigator_depth: i64,
    desired_path_count: i64,
    stop_on_first_path: bool,
    db: tauri::State<'_, Arc<Database>>,
) -> Result<LayersDashboardDto, String> {
    let now = now_utc_rfc3339().map_err(|e| e.to_string())?;
    let clock = SystemClock;
    let engine = BidirectionalLayersEngine::new(db.as_ref(), &clock, 30 * 24 * 3600);
    let budget = InvestigationBudget {
        investigation_id: investigation_id.clone(),
        max_target_depth: max_target_depth.max(1),
        max_investigator_depth: max_investigator_depth.max(1),
        max_accounts: 1000,
        max_expansions: 200,
        max_requests: 500,
        desired_path_count: desired_path_count.max(1),
        stop_on_first_path,
        mode: InvestigationMode::Assisted,
        updated_at: now.clone(),
    };
    engine
        .initialize_investigation_optional(
            &investigation_id,
            &target_account_id,
            investigator_account_id.as_deref(),
            &budget,
        )
        .map_err(|e| e.to_string())?;
    build_layers_dashboard(db.as_ref(), &investigation_id, &now).map_err(|e| e.to_string())
}

#[tauri::command]
fn layers_get_dashboard(
    investigation_id: String,
    db: tauri::State<'_, Arc<Database>>,
) -> Result<LayersDashboardDto, String> {
    let now = now_utc_rfc3339().map_err(|e| e.to_string())?;
    build_layers_dashboard(db.as_ref(), &investigation_id, &now).map_err(|e| e.to_string())
}

#[tauri::command]
fn layers_recommend_candidates(
    investigation_id: String,
    side: String,
    limit: usize,
    db: tauri::State<'_, Arc<Database>>,
) -> Result<Vec<ScoredCandidate>, String> {
    let parsed_side = InvestigationSide::from_str(&side)
        .ok_or_else(|| format!("invalid side: {side}"))?;
    let clock = SystemClock;
    let engine = BidirectionalLayersEngine::new(db.as_ref(), &clock, 30 * 24 * 3600);
    engine
        .recommend_next_candidates(&investigation_id, parsed_side, limit.max(1))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn layers_get_account_dossier(
    investigation_id: String,
    account_id: String,
    db: tauri::State<'_, Arc<Database>>,
) -> Result<AccountIntelligenceDossier, String> {
    let now = now_utc_rfc3339().map_err(|e| e.to_string())?;
    AccountIntelligenceService::build_account_dossier(
        db.as_ref(),
        &investigation_id,
        &account_id,
        30 * 24 * 3600,
        &now,
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn layers_upsert_annotation(
    investigation_id: String,
    account_id: String,
    note: Option<String>,
    tags: Vec<String>,
    user_priority: i64,
    is_excluded: bool,
    db: tauri::State<'_, Arc<Database>>,
) -> Result<AccountAnnotation, String> {
    let now = now_utc_rfc3339().map_err(|e| e.to_string())?;
    let clamped_priority = user_priority.clamp(-1, 1);
    let ann = AccountAnnotation {
        id: new_id(),
        investigation_id,
        account_id,
        note: note.map(|n| n.trim().to_string()).filter(|n| !n.is_empty()),
        tags: tags
            .into_iter()
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .collect(),
        user_priority: clamped_priority,
        is_excluded,
        updated_at: now,
    };
    db.upsert_account_annotation(&ann)
        .map_err(|e| e.to_string())?;
    Ok(ann)
}

#[tauri::command]
fn layers_import_official_export(
    investigation_id: String,
    platform: String,
    root_account_id: String,
    side: String,
    files: Vec<OfficialExportFileInput>,
    db: tauri::State<'_, Arc<Database>>,
) -> Result<OfficialExportIngestSummary, String> {
    let parsed_side = InvestigationSide::from_str(&side)
        .ok_or_else(|| format!("invalid side: {side}"))?;
    let now = now_utc_rfc3339().map_err(|e| e.to_string())?;
    ingest_official_export_into_layers(
        db.as_ref(),
        &investigation_id,
        &platform,
        &root_account_id,
        parsed_side,
        &files,
        &now,
        30 * 24 * 3600,
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn layers_generate_report(
    investigation_id: String,
    format: String,
    db: tauri::State<'_, Arc<Database>>,
    layout: tauri::State<'_, Arc<StorageLayout>>,
) -> Result<GeneratedReportArtifact, String> {
    let parsed_format =
        ReportFormat::from_str(&format).ok_or_else(|| format!("unsupported report format: {format}"))?;
    let now = now_utc_rfc3339().map_err(|e| e.to_string())?;
    LayersReportService::generate_report(
        db.as_ref(),
        &layout.exports_dir,
        &investigation_id,
        parsed_format,
        &now,
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn set_provider_api_key(
    provider: String,
    api_key: String,
    db: tauri::State<'_, Arc<Database>>,
    secrets: tauri::State<'_, Arc<dyn SecretStore>>,
) -> Result<ProviderApiKeyStatusDto, String> {
    let status = set_provider_key(secrets.as_ref(), &provider, &api_key)
        .map_err(|e| e.to_string())?;
    let now = now_utc_rfc3339().map_err(|e| e.to_string())?;
    let _ = db.record_audit_event(&AuditEvent {
        id: new_id(),
        actor: "local_user".to_string(),
        action: "set_provider_api_key".to_string(),
        target_type: "provider".to_string(),
        target_id: provider.trim().to_ascii_lowercase(),
        details_json: "{\"configured\":true}".to_string(),
        created_at: now,
    });
    Ok(status)
}

#[tauri::command]
fn delete_provider_api_key(
    provider: String,
    db: tauri::State<'_, Arc<Database>>,
    secrets: tauri::State<'_, Arc<dyn SecretStore>>,
) -> Result<ProviderApiKeyStatusDto, String> {
    let status = delete_provider_key(secrets.as_ref(), &provider)
        .map_err(|e| e.to_string())?;
    let now = now_utc_rfc3339().map_err(|e| e.to_string())?;
    let _ = db.record_audit_event(&AuditEvent {
        id: new_id(),
        actor: "local_user".to_string(),
        action: "delete_provider_api_key".to_string(),
        target_type: "provider".to_string(),
        target_id: provider.trim().to_ascii_lowercase(),
        details_json: "{\"configured\":false}".to_string(),
        created_at: now,
    });
    Ok(status)
}

#[tauri::command]
fn get_provider_api_key_status(
    secrets: tauri::State<'_, Arc<dyn SecretStore>>,
) -> Result<ProviderApiKeyStatusDto, String> {
    get_provider_key_status(secrets.as_ref()).map_err(|e| e.to_string())
}

fn add_seconds_rfc3339(now_rfc3339: &str, ttl_seconds: i64) -> String {
    use time::OffsetDateTime;
    use time::format_description::well_known::Rfc3339;
    OffsetDateTime::parse(now_rfc3339, &Rfc3339)
        .map(|dt| dt + time::Duration::seconds(ttl_seconds))
        .and_then(|dt| dt.format(&Rfc3339).map_err(|_| time::error::Parse::TryFromParsed(time::error::TryFromParsed::InsufficientInformation)))
        .unwrap_or_else(|_| now_rfc3339.to_string())
}

fn fetch_profile_unified_sync(
    platform: &str,
    username: &str,
    allow_paid_fallback: bool,
    db: &Database,
    secrets: &dyn SecretStore,
) -> Result<AccountProfileSnapshot, String> {
    let now = now_utc_rfc3339().map_err(|e| e.to_string())?;
    let norm = platform.trim().to_ascii_lowercase();
    let target_platform = if norm == "tiktok" || norm == "lamatok" {
        "tiktok"
    } else {
        "instagram"
    };
    let clean_handle = validate_platform_handle(target_platform, username).map_err(|e| match e {
        DomainError::InvalidInput { reason } => reason.to_string(),
        other => other.to_string(),
    })?;

    // Step A: Unified SQLite Cache ($0)
    // Skip partial cached shells (e.g. TikTok oEmbed) when user explicitly confirmed paid refresh.
    let unified_cache_key = format!("profile:any:{target_platform}:{clean_handle}");
    if let Ok(Some(cached_json)) = db.get_cached_provider_payload(&unified_cache_key, &now)
        && let Ok(parsed) = serde_json::from_str::<AccountProfileSnapshot>(&cached_json)
        && !(parsed.is_partial && allow_paid_fallback)
    {
        let _ = db.record_provider_request(&ProviderRequestLogDto {
            id: new_id(),
            provider: "cache".to_string(),
            platform: target_platform.to_string(),
            endpoint: "profile".to_string(),
            target_handle: Some(clean_handle),
            cache_hit: true,
            http_status: Some(200),
            items_returned: 1,
            estimated_cost_usd: 0.0,
            created_at: now,
        });
        return Ok(parsed);
    }

    // Step B: Public Guest Lookup ($0, no cookies/login) when enabled
    let guest_enabled = db
        .get_setting("public_guest_enabled")
        .ok()
        .flatten()
        .is_none_or(|v| v.value_json != "false" && v.value_json != "\"false\"");

    let mut guest_reason = if guest_enabled {
        "guest_unavailable".to_string()
    } else {
        "guest_disabled".to_string()
    };

    if guest_enabled
        && norm != "apify"
        && norm != "hikerapi"
        && norm != "lamatok"
        && let Ok(guest) = PublicGuestConnector::new(target_platform)
    {
        let attempt = guest_guard::acquire(db, target_platform, &now)
            .map_err(|reason| DomainError::InvalidInput { reason })
            .and_then(|()| guest.fetch_profile(&clean_handle, &now));
        if let Err(DomainError::InvalidInput { reason }) = &attempt
            && *reason == "guest_login_wall_or_rate_limited"
        {
            guest_guard::blocked(db, target_platform, &now);
        }
        match attempt {
            Ok(snap) => {
                if snap.is_partial && allow_paid_fallback {
                    guest_reason = "guest_partial_oembed".to_string();
                } else {
                    let ttl_secs = if snap.is_partial { 15 * 60 } else { 24 * 3600 };
                    if let Ok(json_str) = serde_json::to_string(&snap) {
                        let expires_at = add_seconds_rfc3339(&now, ttl_secs);
                        let _ = db.put_cached_provider_payload(
                            &unified_cache_key,
                            "public_guest",
                            target_platform,
                            "profile",
                            &json_str,
                            &now,
                            &expires_at,
                        );
                    }
                    let _ = db.record_provider_request(&ProviderRequestLogDto {
                        id: new_id(),
                        provider: "public_guest".to_string(),
                        platform: target_platform.to_string(),
                        endpoint: "profile".to_string(),
                        target_handle: Some(clean_handle),
                        cache_hit: false,
                        http_status: Some(200),
                        items_returned: 1,
                        estimated_cost_usd: 0.0,
                        created_at: now,
                    });
                    return Ok(snap);
                }
            }
            Err(DomainError::NotFound) => {
                return Err("ACCOUNT_NOT_FOUND|Account does not exist or is unavailable.".to_string());
            }
            Err(DomainError::InvalidInput { reason }) => {
                guest_reason = reason.to_string();
            }
            Err(other) => {
                guest_reason = other.to_string();
            }
        }
    }

    // Step C: Live Provider Fallback (Apify -> HikerAPI / LamaTok) — NEVER silent-spend!
    let provider_name = match norm.as_str() {
        "instagram" => {
            if has_provider_key(secrets, "apify") {
                "apify"
            } else if has_provider_key(secrets, "hikerapi") {
                "hikerapi"
            } else {
                return Err(format!("GUEST_UNAVAILABLE_NO_PAID_KEY|{guest_reason}"));
            }
        }
        "tiktok" => {
            if has_provider_key(secrets, "apify") {
                "apify"
            } else if has_provider_key(secrets, "lamatok") {
                "lamatok"
            } else {
                return Err(format!("GUEST_UNAVAILABLE_NO_PAID_KEY|{guest_reason}"));
            }
        }
        "hikerapi" => "hikerapi",
        "lamatok" => "lamatok",
        "apify" => "apify",
        _ => return Err(format!("unsupported platform: {platform}")),
    };

    if !allow_paid_fallback {
        return Err(format!(
            "PAID_FALLBACK_REQUIRED|{guest_reason}|{provider_name}|0.003"
        ));
    }

    let snap = match provider_name {
        "apify" => {
            let key = require_provider_key(secrets, "apify").map_err(|e| e.to_string())?;
            let client = ApifyConnector::new(key, target_platform).map_err(|e| e.to_string())?;
            client
                .fetch_profile(&clean_handle, &now)
                .map_err(|e| e.to_string())?
        }
        "hikerapi" => {
            let key = require_provider_key(secrets, "hikerapi").map_err(|e| e.to_string())?;
            let client = HikerApiConnector::new(key).map_err(|e| e.to_string())?;
            client
                .fetch_profile_and_stories(&clean_handle, &now)
                .map_err(|e| e.to_string())?
        }
        "lamatok" => {
            let key = require_provider_key(secrets, "lamatok").map_err(|e| e.to_string())?;
            let client = LamaTokConnector::new(key).map_err(|e| e.to_string())?;
            client
                .fetch_profile(&clean_handle, &now)
                .map_err(|e| e.to_string())?
        }
        _ => return Err(format!("unsupported provider: {provider_name}")),
    };

    if let Ok(json_str) = serde_json::to_string(&snap) {
        let expires_at = add_seconds_rfc3339(&now, 24 * 3600);
        let _ = db.put_cached_provider_payload(
            &unified_cache_key,
            provider_name,
            target_platform,
            "profile",
            &json_str,
            &now,
            &expires_at,
        );
    }
    let _ = db.record_provider_request(&ProviderRequestLogDto {
        id: new_id(),
        provider: provider_name.to_string(),
        platform: target_platform.to_string(),
        endpoint: "profile".to_string(),
        target_handle: Some(clean_handle),
        cache_hit: false,
        http_status: Some(200),
        items_returned: 1,
        estimated_cost_usd: 0.0,
        created_at: now,
    });

    Ok(snap)
}

#[tauri::command]
async fn search_platform_accounts(
    platform: String,
    query: String,
    allow_paid_fallback: Option<bool>,
    db: tauri::State<'_, Arc<Database>>,
    secrets: tauri::State<'_, Arc<dyn SecretStore>>,
) -> Result<Vec<PlatformAccountSearchResult>, String> {
    let db_arc = db.inner().clone();
    let secrets_arc = secrets.inner().clone();
    let allow_paid = allow_paid_fallback.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || {
        let clean_query = query.trim().trim_start_matches('@').to_string();
        if clean_query.is_empty() {
            return Ok(Vec::new());
        }
        let snap = fetch_profile_unified_sync(
            &platform,
            &clean_query,
            allow_paid,
            db_arc.as_ref(),
            secrets_arc.as_ref(),
        )?;
        Ok(vec![PlatformAccountSearchResult {
            platform: snap.platform,
            platform_account_id: snap.platform_account_id,
            username: snap.username,
            display_name: snap.display_name,
            avatar_url: snap.avatar_url,
            is_private: snap.is_private,
            is_verified: snap.is_verified,
            followers_count: snap.followers_count,
            following_count: snap.following_count,
        }])
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn fetch_account_profile_snapshot(
    platform: String,
    username: String,
    allow_paid_fallback: Option<bool>,
    db: tauri::State<'_, Arc<Database>>,
    secrets: tauri::State<'_, Arc<dyn SecretStore>>,
) -> Result<AccountProfileSnapshot, String> {
    let db_arc = db.inner().clone();
    let secrets_arc = secrets.inner().clone();
    let allow_paid = allow_paid_fallback.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || {
        fetch_profile_unified_sync(
            &platform,
            &username,
            allow_paid,
            db_arc.as_ref(),
            secrets_arc.as_ref(),
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn layers_run_live_expansion(
    investigation_id: String,
    platform: String,
    max_expansions: Option<i64>,
    db: tauri::State<'_, Arc<Database>>,
    secrets: tauri::State<'_, Arc<dyn SecretStore>>,
    running: tauri::State<'_, LayersRun>,
) -> Result<LiveExpansionReportDto, String> {
    let control = running.start();
    let db_arc = db.inner().clone();
    let secrets_arc = secrets.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let norm = platform.trim().to_ascii_lowercase();
        let now = now_utc_rfc3339().map_err(|e| e.to_string())?;

        if let Some(cap) = max_expansions {
            let mut budget = db_arc
                .get_investigation_budget(&investigation_id)
                .map_err(|e| e.to_string())?
                .unwrap_or_else(|| InvestigationBudget::default_for(&investigation_id, &now));
            budget.max_expansions = cap.max(1);
            budget.updated_at = now.clone();
            db_arc
                .upsert_investigation_budget(&budget)
                .map_err(|e| e.to_string())?;
        }

        let target_platform = if norm == "tiktok" || norm == "lamatok" {
            "tiktok"
        } else {
            "instagram"
        };
        let provider_name = match norm.as_str() {
            "instagram" => {
                if has_provider_key(secrets_arc.as_ref(), "apify") {
                    "apify"
                } else {
                    "hikerapi"
                }
            }
            "tiktok" => {
                if has_provider_key(secrets_arc.as_ref(), "apify") {
                    "apify"
                } else {
                    "lamatok"
                }
            }
            "hikerapi" => "hikerapi",
            "lamatok" => "lamatok",
            "apify" => "apify",
            _ => return Err(format!("unsupported platform: {platform}")),
        };

        let clock = SystemClock;
        let engine = BidirectionalLayersEngine::new(db_arc.as_ref(), &clock, 30 * 24 * 3600);
        let outcome = match provider_name {
            "apify" => {
                let key = require_provider_key(secrets_arc.as_ref(), "apify")
                    .map_err(|e| e.to_string())?;
                let connector =
                    ApifyConnector::new(key, target_platform).map_err(|e| e.to_string())?;
                engine
                    .run_assisted_session(&investigation_id, &connector, &control)
                    .map_err(|e| e.to_string())?
            }
            "hikerapi" => {
                let key = require_provider_key(secrets_arc.as_ref(), "hikerapi")
                    .map_err(|e| e.to_string())?;
                let connector = HikerApiConnector::new(key).map_err(|e| e.to_string())?;
                engine
                    .run_assisted_session(&investigation_id, &connector, &control)
                    .map_err(|e| e.to_string())?
            }
            "lamatok" => {
                let key = require_provider_key(secrets_arc.as_ref(), "lamatok")
                    .map_err(|e| e.to_string())?;
                let connector = LamaTokConnector::new(key).map_err(|e| e.to_string())?;
                engine
                    .run_assisted_session(&investigation_id, &connector, &control)
                    .map_err(|e| e.to_string())?
            }
            _ => return Err(format!("unsupported provider: {provider_name}")),
        };

        let _ = db_arc.record_provider_request(&ProviderRequestLogDto {
            id: new_id(),
            provider: provider_name.to_string(),
            platform: target_platform.to_string(),
            endpoint: "expand".to_string(),
            target_handle: Some(investigation_id),
            cache_hit: false,
            http_status: Some(200),
            items_returned: outcome.requests_used,
            // Apify bills per returned account; this is the upper bound.
            estimated_cost_usd: if provider_name == "apify" {
                outcome.expansions_performed as f64 * 2.0 * APIFY_RESULTS_PER_LIST as f64 * 0.002
            } else {
                0.0
            },
            created_at: now,
        });

        Ok(LiveExpansionReportDto {
            platform: norm,
            expansions_performed: outcome.expansions_performed,
            requests_used: outcome.requests_used,
            directed_paths_found: outcome.directed_paths_found,
            proximity_paths_found: outcome.proximity_paths_found,
            stop_reason: format!("{:?}", outcome.stop_reason),
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn get_apify_quota(
    secrets: tauri::State<'_, Arc<dyn SecretStore>>,
) -> Result<ApifyQuotaSnapshotDto, String> {
    let secrets_arc = secrets.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let key = require_provider_key(secrets_arc.as_ref(), "apify").map_err(|e| e.to_string())?;
        let client = ApifyConnector::new(key, "instagram").map_err(|e| e.to_string())?;
        client.fetch_account_limits().map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn get_provider_usage_summary(
    db: tauri::State<'_, Arc<Database>>,
) -> Result<ProviderUsageSummaryDto, String> {
    db.get_provider_usage_summary(30).map_err(|e| e.to_string())
}

#[tauri::command]
fn clear_provider_cache(
    db: tauri::State<'_, Arc<Database>>,
) -> Result<usize, String> {
    db.clear_provider_cache().map_err(|e| e.to_string())
}

#[tauri::command]
fn layers_list_relationship_buckets(
    investigation_id: String,
    root_account_id: String,
    db: tauri::State<'_, Arc<Database>>,
) -> Result<RelationshipBucketsDto, String> {
    let mut buckets =
        build_relationship_buckets(db.as_ref(), &root_account_id).map_err(|e| e.to_string())?;
    // Only accounts of this investigation: the database is shared between profiles.
    let own: std::collections::HashSet<String> = db
        .list_account_side_states(&investigation_id, None)
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|s| s.account_id)
        .collect();
    for list in [
        &mut buckets.following,
        &mut buckets.followers,
        &mut buckets.mutual,
    ] {
        list.retain(|item| own.contains(&item.account_id));
    }
    Ok(buckets)
}

/// The one LAYERS search that can be running, so the user can stop it.
#[derive(Default)]
struct LayersRun(std::sync::Mutex<DiscoveryControl>);

impl LayersRun {
    fn start(&self) -> DiscoveryControl {
        let control = DiscoveryControl::new();
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = control.clone();
        control
    }
}

#[tauri::command]
fn layers_cancel(running: tauri::State<'_, LayersRun>) {
    running.0.lock().unwrap_or_else(|e| e.into_inner()).cancel();
}

#[tauri::command]
fn list_account_monitors(
    investigation_id: String,
    db: tauri::State<'_, Arc<Database>>,
) -> Result<Vec<AccountMonitorDto>, String> {
    db.list_account_monitors(&investigation_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_account_monitor(
    investigation_id: String,
    account_id: String,
    platform: String,
    handle: String,
    interval_minutes: i64,
    enabled: bool,
    db: tauri::State<'_, Arc<Database>>,
) -> Result<AccountMonitorDto, String> {
    let now = now_utc_rfc3339().map_err(|e| e.to_string())?;
    let clean_handle = validate_platform_handle(&platform, &handle).map_err(|e| e.to_string())?;
    db.upsert_account_monitor(
        &new_id(),
        &investigation_id,
        &account_id,
        &platform.trim().to_ascii_lowercase(),
        &clean_handle,
        interval_minutes,
        enabled,
        &now,
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_account_monitor(
    monitor_id: String,
    db: tauri::State<'_, Arc<Database>>,
) -> Result<(), String> {
    db.delete_account_monitor(&monitor_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn run_monitor_check_now(
    monitor_id: String,
    db: tauri::State<'_, Arc<Database>>,
) -> Result<MonitorCheckResultDto, String> {
    let db_arc = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let now = now_utc_rfc3339().map_err(|e| e.to_string())?;
        let Some((monitor, prev_snap)) = db_arc
            .get_account_monitor_with_snapshot(&monitor_id)
            .map_err(|e| e.to_string())?
        else {
            return Err("monitor_not_found".to_string());
        };

        // Strictly $0 PublicGuestConnector — NEVER touches paid APIs!
        let guest = PublicGuestConnector::new(&monitor.platform).map_err(|e| e.to_string())?;
        let attempt = guest_guard::acquire(&db_arc, &monitor.platform, &now)
            .map_err(|reason| DomainError::InvalidInput { reason })
            .and_then(|()| guest.fetch_profile(&monitor.handle, &now));
        if let Err(DomainError::InvalidInput { reason }) = &attempt
            && *reason == "guest_login_wall_or_rate_limited"
        {
            guest_guard::blocked(&db_arc, &monitor.platform, &now);
        }
        match attempt {
            Ok(curr_snap) => {
                let diff = compute_snapshot_diff(prev_snap.as_ref(), &curr_snap);
                let status = if diff.has_changes { "changed" } else { "ok" };
                let updated = db_arc
                    .record_monitor_check(
                        &monitor.id,
                        &new_id(),
                        &now,
                        status,
                        &diff,
                        Some(&curr_snap),
                    )
                    .map_err(|e| e.to_string())?;
                let _ = db_arc.record_provider_request(&ProviderRequestLogDto {
                    id: new_id(),
                    provider: "public_guest_monitor".to_string(),
                    platform: monitor.platform.clone(),
                    endpoint: "monitor_check".to_string(),
                    target_handle: Some(monitor.handle.clone()),
                    cache_hit: false,
                    http_status: Some(200),
                    items_returned: 1,
                    estimated_cost_usd: 0.0,
                    created_at: now.clone(),
                });
                Ok(MonitorCheckResultDto {
                    monitor: updated,
                    snapshot: Some(curr_snap),
                    diff: diff.clone(),
                    checked_at: now,
                    status: status.to_string(),
                    message: diff.summary,
                })
            }
            Err(err) => {
                let reason = match err {
                    DomainError::InvalidInput { reason } => reason.to_string(),
                    other => other.to_string(),
                };
                let empty_diff = MonitorCheckResultDto {
                    monitor: monitor.clone(),
                    snapshot: prev_snap.clone(),
                    diff: crate::infrastructure::database::MonitorDiffDto {
                        has_changes: false,
                        biography_changed: false,
                        display_name_changed: false,
                        avatar_changed: false,
                        followers_delta: 0,
                        following_delta: 0,
                        posts_delta: 0,
                        privacy_changed: false,
                        verified_changed: false,
                        summary: reason.clone(),
                    },
                    checked_at: now.clone(),
                    status: "guest_blocked".to_string(),
                    message: reason.clone(),
                };
                let updated = db_arc
                    .record_monitor_check(
                        &monitor.id,
                        &new_id(),
                        &now,
                        "guest_blocked",
                        &empty_diff.diff,
                        None,
                    )
                    .map_err(|e| e.to_string())?;
                Ok(MonitorCheckResultDto {
                    monitor: updated,
                    ..empty_diff
                })
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn check_github_releases(
    repo_slug: Option<String>,
    current_version: Option<String>,
    db: tauri::State<'_, Arc<Database>>,
    secrets: tauri::State<'_, Arc<dyn SecretStore>>,
) -> Result<Vec<GithubReleaseDto>, String> {
    let db_arc = db.inner().clone();
    let secrets_arc = secrets.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let configured_repo = repo_slug
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                db_arc
                    .get_setting("github_repo_slug")
                    .ok()
                    .flatten()
                    .map(|s| s.value_json.trim_matches('"').to_string())
                    .filter(|s| !s.trim().is_empty())
            })
            .unwrap_or_else(|| "Zauuuid/ressless-releases".to_string());
        let token = secrets_arc.get_secret("github").ok().flatten();
        let ver = current_version.unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string());
        let client = GithubReleasesClient::new().map_err(|e| e.to_string())?;
        client
            .list_releases(&configured_repo, token.as_deref(), &ver)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn download_and_launch_release(
    download_url: String,
    filename: String,
    expected_sha256: Option<String>,
    tag_name: Option<String>,
    app: tauri::AppHandle,
    layout: tauri::State<'_, Arc<StorageLayout>>,
) -> Result<String, String> {
    let layout_arc = layout.inner().clone();
    let app_handle = app.clone();
    let tag_clone = tag_name.clone();
    validate_release_download(&download_url, expected_sha256.as_deref())
        .map_err(|e| e.to_string())?;
    let installer_path = tauri::async_runtime::spawn_blocking(move || {
        let updates_dir = layout_arc.base_dir.join("updates");
        let client = GithubReleasesClient::new().map_err(|e| e.to_string())?;
        let mut last_percent: u8 = 0;
        let _ = app_handle.emit(
            "updater:progress",
            UpdateProgressEvent {
                stage: "downloading".to_string(),
                tag_name: tag_clone.clone(),
                downloaded_bytes: 0,
                total_bytes: None,
                percent: 0,
            },
        );
        let path = client
            .download_installer_with_progress(
                &download_url,
                &filename,
                &updates_dir,
                None,
                expected_sha256.as_deref(),
                |downloaded, total| {
                    let pct = total
                        .filter(|t| *t > 0)
                        .map(|t| ((downloaded.saturating_mul(100)) / t).min(100) as u8)
                        .unwrap_or(0);
                    if pct >= last_percent.saturating_add(2) || pct == 100 {
                        last_percent = pct;
                        let _ = app_handle.emit(
                            "updater:progress",
                            UpdateProgressEvent {
                                stage: "downloading".to_string(),
                                tag_name: tag_clone.clone(),
                                downloaded_bytes: downloaded,
                                total_bytes: total,
                                percent: pct,
                            },
                        );
                    }
                },
            )
            .map_err(|e| e.to_string())?;
        let _ = app_handle.emit(
            "updater:progress",
            UpdateProgressEvent {
                stage: "verifying".to_string(),
                tag_name: tag_clone.clone(),
                downloaded_bytes: 0,
                total_bytes: None,
                percent: 100,
            },
        );
        let _ = app_handle.emit(
            "updater:progress",
            UpdateProgressEvent {
                stage: "installing".to_string(),
                tag_name: tag_clone.clone(),
                downloaded_bytes: 0,
                total_bytes: None,
                percent: 100,
            },
        );
        GithubReleasesClient::launch_silent_in_app_update(&path).map_err(|e| e.to_string())?;
        let _ = app_handle.emit(
            "updater:progress",
            UpdateProgressEvent {
                stage: "relaunching".to_string(),
                tag_name: tag_clone,
                downloaded_bytes: 0,
                total_bytes: None,
                percent: 100,
            },
        );
        std::thread::sleep(std::time::Duration::from_millis(350));
        Ok::<String, String>(path.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| e.to_string())??;

    app.exit(0);
    Ok(installer_path)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(LayersRun::default())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_local_data_dir()
                .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;
            let layout = StorageLayout::from_data_dir(&data_dir)
                .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;
            let db = Database::open(&layout.db_path)
                .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;
            let job_manager = Arc::new(DiscoveryJobManager::new());
            let _ = job_manager.reclaim_stale_runs(&db);
            let secret_store: Arc<dyn SecretStore> = Arc::new(OsSecretStore);
            app.manage(Arc::new(db));
            app.manage(Arc::new(layout));
            app.manage(job_manager);
            app.manage(secret_store);

            #[cfg(target_os = "windows")]
            if let Some(window) = app.get_webview_window("main") {
                let _ = window_vibrancy::apply_acrylic(&window, Some((10, 12, 16, 135)))
                    .or_else(|_| window_vibrancy::apply_mica(&window, Some(true)));
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_health,
            get_investigation_timeline,
            get_investigation_evidence,
            export_investigation_bundle,
            list_investigations,
            create_investigation,
            delete_investigation,
            list_subjects,
            create_subject,
            add_account,
            get_app_setting,
            set_app_setting,
            get_storage_usage,
            cleanup_storage,
            create_backup,
            list_backups,
            restore_backup,
            compact_database,
            export_investigation_compressed,
            list_audit_events,
            list_investigation_audit_events,
            create_followup_investigation,
            purge_expired_investigations,
            validate_import_payload,
            list_investigation_accounts,
            list_discovered_accounts,
            start_discovery_job,
            pause_discovery_job,
            resume_discovery_job,
            cancel_discovery_job,
            get_discovery_job_status,
            layers_initialize_investigation,
            layers_get_dashboard,
            layers_recommend_candidates,
            layers_get_account_dossier,
            layers_upsert_annotation,
            layers_import_official_export,
            layers_generate_report,
            set_provider_api_key,
            delete_provider_api_key,
            get_provider_api_key_status,
            search_platform_accounts,
            fetch_account_profile_snapshot,
            layers_run_live_expansion,
            layers_cancel,
            layers_list_relationship_buckets,
            get_apify_quota,
            get_provider_usage_summary,
            clear_provider_cache,
            list_account_monitors,
            upsert_account_monitor,
            delete_account_monitor,
            run_monitor_check_now,
            check_github_releases,
            download_and_launch_release
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_health_reports_ressless_and_version() {
        let health = build_app_health(1);
        assert_eq!(health.app_name, "RessLess");
        assert_eq!(health.version, env!("CARGO_PKG_VERSION"));
        assert_eq!(health.db_schema_version, 1);
        assert_eq!(health.status, "ready");
    }
}
