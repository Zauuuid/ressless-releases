use super::entities::*;
use super::error::DomainError;

pub trait InvestigationRepository {
    fn create_investigation(&self, item: &Investigation) -> Result<(), DomainError>;
    fn get_investigation(&self, id: &str) -> Result<Option<Investigation>, DomainError>;
    fn list_investigations(&self) -> Result<Vec<Investigation>, DomainError>;
    fn update_investigation_status(
        &self,
        id: &str,
        status: InvestigationStatus,
        retention_days: Option<i64>,
        updated_at: &str,
    ) -> Result<bool, DomainError>;
    fn delete_investigation_explicit(
        &self,
        investigation_id: &str,
        actor: &str,
        reason: &str,
    ) -> Result<bool, DomainError>;
    fn purge_expired_investigations(
        &self,
        now_rfc3339: &str,
        actor: &str,
    ) -> Result<usize, DomainError>;
}

pub trait SubjectRepository {
    fn create_subject(&self, item: &Subject) -> Result<(), DomainError>;
    fn list_subjects_for_investigation(
        &self,
        investigation_id: &str,
    ) -> Result<Vec<Subject>, DomainError>;
    fn link_subject_account(&self, link: &SubjectAccountLink) -> Result<(), DomainError>;
    fn list_links_for_subject(
        &self,
        subject_id: &str,
    ) -> Result<Vec<SubjectAccountLink>, DomainError>;
}

pub trait AccountRepository {
    fn create_account(&self, item: &Account) -> Result<(), DomainError>;
    fn upsert_account(&self, item: &Account) -> Result<Account, DomainError>;
    fn get_account_by_canonical_key(&self, key: &str) -> Result<Option<Account>, DomainError>;
    fn get_account(&self, id: &str) -> Result<Option<Account>, DomainError>;
    fn list_accounts(&self) -> Result<Vec<Account>, DomainError>;
    fn list_accounts_for_investigation(
        &self,
        investigation_id: &str,
    ) -> Result<Vec<Account>, DomainError>;
    fn add_account_alias(&self, alias: &AccountAlias) -> Result<(), DomainError>;
    fn list_account_aliases(&self, account_id: &str) -> Result<Vec<AccountAlias>, DomainError>;
}

pub trait RelationshipRepository {
    fn upsert_relationship(&self, item: &Relationship) -> Result<(), DomainError>;
    fn get_relationship_by_canonical_key(
        &self,
        key: &str,
    ) -> Result<Option<Relationship>, DomainError>;
    fn list_relationships_from_account(
        &self,
        source_account_id: &str,
        relationship_type: Option<&str>,
    ) -> Result<Vec<Relationship>, DomainError>;
    fn update_relationship_check_times(
        &self,
        id: &str,
        last_seen_at: Option<&str>,
        last_checked_at: &str,
    ) -> Result<bool, DomainError>;
}

pub trait ObservationRepository {
    fn record_relationship_observation(
        &self,
        obs: &RelationshipObservation,
    ) -> Result<(), DomainError>;
    fn list_relationship_observations(
        &self,
        relationship_id: &str,
    ) -> Result<Vec<RelationshipObservation>, DomainError>;
    fn record_account_observation(&self, obs: &AccountObservation) -> Result<(), DomainError>;
    fn list_account_observations(
        &self,
        account_id: &str,
        field_name: &str,
    ) -> Result<Vec<AccountObservation>, DomainError>;
}

pub trait ExplorationRunRepository {
    fn create_run(&self, run: &ExplorationRun) -> Result<(), DomainError>;
    fn get_run(&self, id: &str) -> Result<Option<ExplorationRun>, DomainError>;
    fn list_runs_for_investigation(
        &self,
        investigation_id: &str,
    ) -> Result<Vec<ExplorationRun>, DomainError>;
    fn update_run_status(
        &self,
        id: &str,
        status: ExplorationRunStatus,
        started_at: Option<&str>,
        ended_at: Option<&str>,
    ) -> Result<bool, DomainError>;
    fn add_run_member(&self, member: &ExplorationRunMember) -> Result<(), DomainError>;
    fn list_run_members(&self, run_id: &str) -> Result<Vec<ExplorationRunMember>, DomainError>;
}

pub trait JobRepository {
    fn enqueue_job(&self, job: &CollectionJob) -> Result<(), DomainError>;
    fn list_eligible_jobs(
        &self,
        now_rfc3339: &str,
        limit: usize,
    ) -> Result<Vec<CollectionJob>, DomainError>;
    fn list_run_jobs_by_state(
        &self,
        run_id: &str,
        states: &[CollectionJobState],
    ) -> Result<Vec<CollectionJob>, DomainError>;
    fn reclaim_running_jobs(&self, run_id: &str, now_rfc3339: &str) -> Result<usize, DomainError>;
    fn update_job_state(
        &self,
        id: &str,
        state: CollectionJobState,
        attempt_count: i64,
        next_eligible_at: &str,
        last_error_code: Option<&str>,
        updated_at: &str,
    ) -> Result<bool, DomainError>;
}

pub trait ConnectorCapabilityRepository {
    fn upsert_capability(&self, cap: &ConnectorCapability) -> Result<(), DomainError>;
    fn get_capability(
        &self,
        connector_id: &str,
        version: &str,
    ) -> Result<Option<ConnectorCapability>, DomainError>;
}

pub trait SnapshotEvidenceRepository {
    fn create_snapshot(&self, snapshot: &Snapshot) -> Result<(), DomainError>;
    fn list_snapshots(&self, investigation_id: &str) -> Result<Vec<Snapshot>, DomainError>;
    fn add_evidence_item(&self, item: &EvidenceItem) -> Result<(), DomainError>;
    fn list_evidence_items(&self, investigation_id: &str)
    -> Result<Vec<EvidenceItem>, DomainError>;
}

pub trait AuditRepository {
    fn record_audit_event(&self, event: &AuditEvent) -> Result<(), DomainError>;
    fn list_audit_events(&self, limit: usize) -> Result<Vec<AuditEvent>, DomainError>;
}

pub trait ArchiveRepository {
    fn record_archive(&self, archive: &ArchiveRecord) -> Result<(), DomainError>;
    fn list_archives(&self, investigation_id: &str) -> Result<Vec<ArchiveRecord>, DomainError>;
    fn update_archive_status(
        &self,
        id: &str,
        status: ArchiveRestoreStatus,
    ) -> Result<bool, DomainError>;
}

pub trait SettingsRepository {
    fn set_setting(&self, setting: &AppSetting) -> Result<(), DomainError>;
    fn get_setting(&self, key: &str) -> Result<Option<AppSetting>, DomainError>;
}
