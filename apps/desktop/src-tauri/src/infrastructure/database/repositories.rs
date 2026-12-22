use rusqlite::{ErrorCode, OptionalExtension, Row, params};
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};

use super::Database;
use crate::domain::{
    Account, AccountAlias, AccountObservation, AccountRepository, AppSetting, ArchiveRecord,
    ArchiveRepository, ArchiveRestoreStatus, AuditEvent, AuditRepository, CollectionJob,
    CollectionJobState, ConnectorCapability, ConnectorCapabilityRepository, DomainError,
    EvidenceItem, ExplorationMode, ExplorationRun, ExplorationRunMember, ExplorationRunRepository,
    ExplorationRunStatus, Investigation, InvestigationRepository, InvestigationStatus, JobRepository,
    LinkReviewStatus, ObservationRepository, ObservationState, Relationship,
    RelationshipDirection, RelationshipObservation, RelationshipRepository, RunMemberEntityType,
    ScanCompleteness, SettingsRepository, Snapshot, SnapshotEvidenceRepository, Subject,
    SubjectAccountLink, SubjectRepository, new_id, now_utc_rfc3339, validate_setting_key,
};

fn map_sqlite_err(err: rusqlite::Error) -> DomainError {
    match err {
        rusqlite::Error::SqliteFailure(sqlite_err, _) => match sqlite_err.code {
            ErrorCode::ConstraintViolation => DomainError::Conflict,
            _ => DomainError::StorageFailure,
        },
        _ => DomainError::StorageFailure,
    }
}

fn enum_err() -> rusqlite::Error {
    rusqlite::Error::InvalidQuery
}

fn row_to_investigation(row: &Row<'_>) -> rusqlite::Result<Investigation> {
    let status_str: String = row.get(3)?;
    let status = InvestigationStatus::from_str(&status_str).ok_or_else(enum_err)?;
    Ok(Investigation {
        id: row.get(0)?,
        title: row.get(1)?,
        description: row.get(2)?,
        status,
        retention_days: row.get(4)?,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
    })
}

fn row_to_subject(row: &Row<'_>) -> rusqlite::Result<Subject> {
    Ok(Subject {
        id: row.get(0)?,
        investigation_id: row.get(1)?,
        display_label: row.get(2)?,
        notes: row.get(3)?,
        created_at: row.get(4)?,
        updated_at: row.get(5)?,
    })
}

fn row_to_subject_link(row: &Row<'_>) -> rusqlite::Result<SubjectAccountLink> {
    let status_str: String = row.get(6)?;
    let review_status = LinkReviewStatus::from_str(&status_str).ok_or_else(enum_err)?;
    Ok(SubjectAccountLink {
        id: row.get(0)?,
        subject_id: row.get(1)?,
        account_id: row.get(2)?,
        link_type: row.get(3)?,
        confidence: row.get(4)?,
        provenance: row.get(5)?,
        review_status,
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
    })
}

fn row_to_account(row: &Row<'_>) -> rusqlite::Result<Account> {
    Ok(Account {
        id: row.get(0)?,
        platform: row.get(1)?,
        platform_account_id: row.get(2)?,
        canonical_key: row.get(3)?,
        primary_handle: row.get(4)?,
        display_name: row.get(5)?,
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
    })
}

fn row_to_account_alias(row: &Row<'_>) -> rusqlite::Result<AccountAlias> {
    Ok(AccountAlias {
        id: row.get(0)?,
        account_id: row.get(1)?,
        handle: row.get(2)?,
        observed_from: row.get(3)?,
        observed_until: row.get(4)?,
        source: row.get(5)?,
        created_at: row.get(6)?,
    })
}

fn row_to_relationship(row: &Row<'_>) -> rusqlite::Result<Relationship> {
    let dir_str: String = row.get(4)?;
    let direction = RelationshipDirection::from_str(&dir_str).ok_or_else(enum_err)?;
    Ok(Relationship {
        id: row.get(0)?,
        source_account_id: row.get(1)?,
        target_account_id: row.get(2)?,
        relationship_type: row.get(3)?,
        direction,
        canonical_key: row.get(5)?,
        first_seen_at: row.get(6)?,
        last_seen_at: row.get(7)?,
        last_checked_at: row.get(8)?,
        created_at: row.get(9)?,
    })
}

fn row_to_rel_observation(row: &Row<'_>) -> rusqlite::Result<RelationshipObservation> {
    let state_str: String = row.get(5)?;
    let comp_str: String = row.get(6)?;
    Ok(RelationshipObservation {
        id: row.get(0)?,
        relationship_id: row.get(1)?,
        run_id: row.get(2)?,
        source: row.get(3)?,
        authorization_scope: row.get(4)?,
        observation_state: ObservationState::from_str(&state_str).ok_or_else(enum_err)?,
        scan_completeness: ScanCompleteness::from_str(&comp_str).ok_or_else(enum_err)?,
        observed_at: row.get(7)?,
        created_at: row.get(8)?,
    })
}

fn row_to_acc_observation(row: &Row<'_>) -> rusqlite::Result<AccountObservation> {
    let state_str: String = row.get(7)?;
    let comp_str: String = row.get(8)?;
    Ok(AccountObservation {
        id: row.get(0)?,
        account_id: row.get(1)?,
        run_id: row.get(2)?,
        field_name: row.get(3)?,
        field_value_json: row.get(4)?,
        source: row.get(5)?,
        authorization_scope: row.get(6)?,
        observation_state: ObservationState::from_str(&state_str).ok_or_else(enum_err)?,
        scan_completeness: ScanCompleteness::from_str(&comp_str).ok_or_else(enum_err)?,
        freshness_policy: row.get(9)?,
        observed_at: row.get(10)?,
        last_checked_at: row.get(11)?,
        created_at: row.get(12)?,
    })
}

fn row_to_run(row: &Row<'_>) -> rusqlite::Result<ExplorationRun> {
    let mode_str: String = row.get(3)?;
    let status_str: String = row.get(9)?;
    Ok(ExplorationRun {
        id: row.get(0)?,
        investigation_id: row.get(1)?,
        root_account_id: row.get(2)?,
        mode: ExplorationMode::from_str(&mode_str).ok_or_else(enum_err)?,
        max_depth: row.get(4)?,
        max_accounts: row.get(5)?,
        max_edges: row.get(6)?,
        requested_fields_json: row.get(7)?,
        budgets_json: row.get(8)?,
        status: ExplorationRunStatus::from_str(&status_str).ok_or_else(enum_err)?,
        started_at: row.get(10)?,
        ended_at: row.get(11)?,
        created_at: row.get(12)?,
    })
}

fn row_to_run_member(row: &Row<'_>) -> rusqlite::Result<ExplorationRunMember> {
    let et_str: String = row.get(2)?;
    Ok(ExplorationRunMember {
        id: row.get(0)?,
        run_id: row.get(1)?,
        entity_type: RunMemberEntityType::from_str(&et_str).ok_or_else(enum_err)?,
        entity_id: row.get(3)?,
        discovered_depth: row.get(4)?,
        inclusion_reason: row.get(5)?,
        created_at: row.get(6)?,
    })
}

fn row_to_job(row: &Row<'_>) -> rusqlite::Result<CollectionJob> {
    let state_str: String = row.get(5)?;
    Ok(CollectionJob {
        id: row.get(0)?,
        run_id: row.get(1)?,
        idempotency_key: row.get(2)?,
        job_type: row.get(3)?,
        payload_json: row.get(4)?,
        state: CollectionJobState::from_str(&state_str).ok_or_else(enum_err)?,
        attempt_count: row.get(6)?,
        max_attempts: row.get(7)?,
        next_eligible_at: row.get(8)?,
        last_error_code: row.get(9)?,
        created_at: row.get(10)?,
        updated_at: row.get(11)?,
    })
}

impl InvestigationRepository for Database {
    fn create_investigation(&self, item: &Investigation) -> Result<(), DomainError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO investigations (id, title, description, status, retention_days, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                item.id,
                item.title,
                item.description,
                item.status.as_str(),
                item.retention_days,
                item.created_at,
                item.updated_at
            ],
        )
        .map_err(map_sqlite_err)?;
        Ok(())
    }

    fn get_investigation(&self, id: &str) -> Result<Option<Investigation>, DomainError> {
        let conn = self.lock_conn()?;
        conn.query_row(
            "SELECT id, title, description, status, retention_days, created_at, updated_at
             FROM investigations WHERE id = ?1",
            params![id],
            row_to_investigation,
        )
        .optional()
        .map_err(map_sqlite_err)
    }

    fn list_investigations(&self) -> Result<Vec<Investigation>, DomainError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, title, description, status, retention_days, created_at, updated_at
                 FROM investigations ORDER BY created_at DESC",
            )
            .map_err(map_sqlite_err)?;
        let rows = stmt
            .query_map([], row_to_investigation)
            .map_err(map_sqlite_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sqlite_err)
    }

    fn update_investigation_status(
        &self,
        id: &str,
        status: InvestigationStatus,
        retention_days: Option<i64>,
        updated_at: &str,
    ) -> Result<bool, DomainError> {
        let conn = self.lock_conn()?;
        let changes = conn
            .execute(
                "UPDATE investigations
                 SET status = ?2, retention_days = ?3, updated_at = ?4
                 WHERE id = ?1",
                params![id, status.as_str(), retention_days, updated_at],
            )
            .map_err(map_sqlite_err)?;
        Ok(changes > 0)
    }

    fn delete_investigation_explicit(
        &self,
        investigation_id: &str,
        actor: &str,
        reason: &str,
    ) -> Result<bool, DomainError> {
        let mut conn = self.lock_conn()?;
        let tx = conn.transaction().map_err(map_sqlite_err)?;
        let changes = tx
            .execute(
                "DELETE FROM investigations WHERE id = ?1",
                params![investigation_id],
            )
            .map_err(map_sqlite_err)?;

        if changes > 0 {
            let now = now_utc_rfc3339()?;
            let details = serde_json::json!({ "reason": reason }).to_string();
            tx.execute(
                "INSERT INTO audit_events (id, actor, action, target_type, target_id, details_json, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    new_id(),
                    actor,
                    "delete_investigation_explicit",
                    "investigation",
                    investigation_id,
                    details,
                    now
                ],
            )
            .map_err(map_sqlite_err)?;
        }

        tx.commit().map_err(map_sqlite_err)?;
        Ok(changes > 0)
    }

    fn purge_expired_investigations(
        &self,
        now_rfc3339: &str,
        actor: &str,
    ) -> Result<usize, DomainError> {
        let now_dt = OffsetDateTime::parse(now_rfc3339, &Rfc3339).map_err(|_| {
            DomainError::InvalidInput {
                reason: "invalid RFC3339 timestamp",
            }
        })?;

        let mut conn = self.lock_conn()?;
        let tx = conn.transaction().map_err(map_sqlite_err)?;

        let candidates: Vec<(String, i64, String)> = {
            let mut stmt = tx
                .prepare(
                    "SELECT id, retention_days, updated_at
                     FROM investigations
                     WHERE status = 'pending_deletion' AND retention_days IS NOT NULL",
                )
                .map_err(map_sqlite_err)?;
            let rows = stmt
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
                .map_err(map_sqlite_err)?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(map_sqlite_err)?
        };

        let mut purged = 0usize;
        for (inv_id, retention_days, updated_at) in candidates {
            let updated_dt = OffsetDateTime::parse(&updated_at, &Rfc3339).map_err(|_| {
                DomainError::InvalidInput {
                    reason: "invalid stored updated_at timestamp",
                }
            })?;
            let expire_at = updated_dt + Duration::days(retention_days);
            if expire_at <= now_dt {
                let changes = tx
                    .execute("DELETE FROM investigations WHERE id = ?1", params![inv_id])
                    .map_err(map_sqlite_err)?;
                if changes > 0 {
                    purged += 1;
                    let details = serde_json::json!({
                        "reason": "retention_expired",
                        "retentionDays": retention_days
                    })
                    .to_string();
                    tx.execute(
                        "INSERT INTO audit_events (id, actor, action, target_type, target_id, details_json, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                        params![
                            new_id(),
                            actor,
                            "purge_expired_investigation",
                            "investigation",
                            inv_id,
                            details,
                            now_rfc3339
                        ],
                    )
                    .map_err(map_sqlite_err)?;
                }
            }
        }

        tx.commit().map_err(map_sqlite_err)?;
        Ok(purged)
    }
}

impl SubjectRepository for Database {
    fn create_subject(&self, item: &Subject) -> Result<(), DomainError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO subjects (id, investigation_id, display_label, notes, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                item.id,
                item.investigation_id,
                item.display_label,
                item.notes,
                item.created_at,
                item.updated_at
            ],
        )
        .map_err(map_sqlite_err)?;
        Ok(())
    }

    fn list_subjects_for_investigation(
        &self,
        investigation_id: &str,
    ) -> Result<Vec<Subject>, DomainError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, investigation_id, display_label, notes, created_at, updated_at
                 FROM subjects WHERE investigation_id = ?1 ORDER BY created_at ASC",
            )
            .map_err(map_sqlite_err)?;
        let rows = stmt
            .query_map(params![investigation_id], row_to_subject)
            .map_err(map_sqlite_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sqlite_err)
    }

    fn link_subject_account(&self, link: &SubjectAccountLink) -> Result<(), DomainError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO subject_account_links
             (id, subject_id, account_id, link_type, confidence, provenance, review_status, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                link.id,
                link.subject_id,
                link.account_id,
                link.link_type,
                link.confidence,
                link.provenance,
                link.review_status.as_str(),
                link.created_at,
                link.updated_at
            ],
        )
        .map_err(map_sqlite_err)?;
        Ok(())
    }

    fn list_links_for_subject(
        &self,
        subject_id: &str,
    ) -> Result<Vec<SubjectAccountLink>, DomainError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, subject_id, account_id, link_type, confidence, provenance, review_status, created_at, updated_at
                 FROM subject_account_links WHERE subject_id = ?1 ORDER BY created_at ASC",
            )
            .map_err(map_sqlite_err)?;
        let rows = stmt
            .query_map(params![subject_id], row_to_subject_link)
            .map_err(map_sqlite_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sqlite_err)
    }
}

impl AccountRepository for Database {
    fn create_account(&self, item: &Account) -> Result<(), DomainError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO accounts
             (id, platform, platform_account_id, canonical_key, primary_handle, display_name, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                item.id,
                item.platform,
                item.platform_account_id,
                item.canonical_key,
                item.primary_handle,
                item.display_name,
                item.created_at,
                item.updated_at
            ],
        )
        .map_err(map_sqlite_err)?;
        Ok(())
    }

    fn upsert_account(&self, item: &Account) -> Result<Account, DomainError> {
        let mut conn = self.lock_conn()?;
        let tx = conn.transaction().map_err(map_sqlite_err)?;
        let existing: Option<Account> = tx
            .query_row(
                "SELECT id, platform, platform_account_id, canonical_key, primary_handle, display_name, created_at, updated_at
                 FROM accounts WHERE canonical_key = ?1",
                params![item.canonical_key],
                row_to_account,
            )
            .optional()
            .map_err(map_sqlite_err)?;

        let result = if let Some(mut found) = existing {
            tx.execute(
                "UPDATE accounts
                 SET primary_handle = COALESCE(?2, primary_handle),
                     display_name = COALESCE(?3, display_name),
                     updated_at = ?4
                 WHERE id = ?1",
                params![
                    found.id,
                    item.primary_handle,
                    item.display_name,
                    item.updated_at
                ],
            )
            .map_err(map_sqlite_err)?;
            if let Some(ref handle) = item.primary_handle {
                found.primary_handle = Some(handle.clone());
            }
            if let Some(ref name) = item.display_name {
                found.display_name = Some(name.clone());
            }
            found.updated_at = item.updated_at.clone();
            found
        } else {
            tx.execute(
                "INSERT INTO accounts
                 (id, platform, platform_account_id, canonical_key, primary_handle, display_name, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    item.id,
                    item.platform,
                    item.platform_account_id,
                    item.canonical_key,
                    item.primary_handle,
                    item.display_name,
                    item.created_at,
                    item.updated_at
                ],
            )
            .map_err(map_sqlite_err)?;
            item.clone()
        };

        tx.commit().map_err(map_sqlite_err)?;
        Ok(result)
    }

    fn get_account_by_canonical_key(&self, key: &str) -> Result<Option<Account>, DomainError> {
        let conn = self.lock_conn()?;
        conn.query_row(
            "SELECT id, platform, platform_account_id, canonical_key, primary_handle, display_name, created_at, updated_at
             FROM accounts WHERE canonical_key = ?1",
            params![key],
            row_to_account,
        )
        .optional()
        .map_err(map_sqlite_err)
    }

    fn get_account(&self, id: &str) -> Result<Option<Account>, DomainError> {
        let conn = self.lock_conn()?;
        conn.query_row(
            "SELECT id, platform, platform_account_id, canonical_key, primary_handle, display_name, created_at, updated_at
             FROM accounts WHERE id = ?1",
            params![id],
            row_to_account,
        )
        .optional()
        .map_err(map_sqlite_err)
    }

    fn list_accounts(&self) -> Result<Vec<Account>, DomainError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, platform, platform_account_id, canonical_key, primary_handle, display_name, created_at, updated_at
                 FROM accounts ORDER BY created_at DESC",
            )
            .map_err(map_sqlite_err)?;
        let rows = stmt
            .query_map([], row_to_account)
            .map_err(map_sqlite_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sqlite_err)
    }

    fn list_accounts_for_investigation(
        &self,
        investigation_id: &str,
    ) -> Result<Vec<Account>, DomainError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT DISTINCT a.id, a.platform, a.platform_account_id, a.canonical_key,
                        a.primary_handle, a.display_name, a.created_at, a.updated_at
                 FROM accounts a
                 WHERE a.id IN (
                     SELECT sal.account_id
                     FROM subject_account_links sal
                     INNER JOIN subjects s ON s.id = sal.subject_id
                     WHERE s.investigation_id = ?1
                 )
                 OR a.id IN (
                     SELECT erm.entity_id
                     FROM exploration_run_members erm
                     INNER JOIN exploration_runs er ON er.id = erm.run_id
                     WHERE er.investigation_id = ?1 AND erm.entity_type = 'account'
                 )
                 ORDER BY a.created_at ASC",
            )
            .map_err(map_sqlite_err)?;
        let rows = stmt
            .query_map(params![investigation_id], row_to_account)
            .map_err(map_sqlite_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sqlite_err)
    }

    fn add_account_alias(&self, alias: &AccountAlias) -> Result<(), DomainError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO account_aliases (id, account_id, handle, observed_from, observed_until, source, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                alias.id,
                alias.account_id,
                alias.handle,
                alias.observed_from,
                alias.observed_until,
                alias.source,
                alias.created_at
            ],
        )
        .map_err(map_sqlite_err)?;
        Ok(())
    }

    fn list_account_aliases(&self, account_id: &str) -> Result<Vec<AccountAlias>, DomainError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, account_id, handle, observed_from, observed_until, source, created_at
                 FROM account_aliases WHERE account_id = ?1 ORDER BY observed_from DESC",
            )
            .map_err(map_sqlite_err)?;
        let rows = stmt
            .query_map(params![account_id], row_to_account_alias)
            .map_err(map_sqlite_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sqlite_err)
    }
}

impl RelationshipRepository for Database {
    fn upsert_relationship(&self, item: &Relationship) -> Result<(), DomainError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO relationships
             (id, source_account_id, target_account_id, relationship_type, direction, canonical_key, first_seen_at, last_seen_at, last_checked_at, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(canonical_key) DO UPDATE SET
               last_seen_at = COALESCE(excluded.last_seen_at, relationships.last_seen_at),
               last_checked_at = COALESCE(excluded.last_checked_at, relationships.last_checked_at)",
            params![
                item.id,
                item.source_account_id,
                item.target_account_id,
                item.relationship_type,
                item.direction.as_str(),
                item.canonical_key,
                item.first_seen_at,
                item.last_seen_at,
                item.last_checked_at,
                item.created_at
            ],
        )
        .map_err(map_sqlite_err)?;
        Ok(())
    }

    fn get_relationship_by_canonical_key(
        &self,
        key: &str,
    ) -> Result<Option<Relationship>, DomainError> {
        let conn = self.lock_conn()?;
        conn.query_row(
            "SELECT id, source_account_id, target_account_id, relationship_type, direction, canonical_key, first_seen_at, last_seen_at, last_checked_at, created_at
             FROM relationships WHERE canonical_key = ?1",
            params![key],
            row_to_relationship,
        )
        .optional()
        .map_err(map_sqlite_err)
    }

    fn list_relationships_from_account(
        &self,
        source_account_id: &str,
        relationship_type: Option<&str>,
    ) -> Result<Vec<Relationship>, DomainError> {
        let conn = self.lock_conn()?;
        if let Some(rel_type) = relationship_type {
            let mut stmt = conn
                .prepare(
                    "SELECT id, source_account_id, target_account_id, relationship_type, direction, canonical_key, first_seen_at, last_seen_at, last_checked_at, created_at
                     FROM relationships
                     WHERE source_account_id = ?1 AND relationship_type = ?2
                     ORDER BY first_seen_at ASC",
                )
                .map_err(map_sqlite_err)?;
            let rows = stmt
                .query_map(params![source_account_id, rel_type], row_to_relationship)
                .map_err(map_sqlite_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_sqlite_err)
        } else {
            let mut stmt = conn
                .prepare(
                    "SELECT id, source_account_id, target_account_id, relationship_type, direction, canonical_key, first_seen_at, last_seen_at, last_checked_at, created_at
                     FROM relationships
                     WHERE source_account_id = ?1
                     ORDER BY first_seen_at ASC",
                )
                .map_err(map_sqlite_err)?;
            let rows = stmt
                .query_map(params![source_account_id], row_to_relationship)
                .map_err(map_sqlite_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_sqlite_err)
        }
    }

    fn update_relationship_check_times(
        &self,
        id: &str,
        last_seen_at: Option<&str>,
        last_checked_at: &str,
    ) -> Result<bool, DomainError> {
        let conn = self.lock_conn()?;
        let changes = conn
            .execute(
                "UPDATE relationships
                 SET last_seen_at = COALESCE(?2, last_seen_at), last_checked_at = ?3
                 WHERE id = ?1",
                params![id, last_seen_at, last_checked_at],
            )
            .map_err(map_sqlite_err)?;
        Ok(changes > 0)
    }
}

impl ObservationRepository for Database {
    fn record_relationship_observation(
        &self,
        obs: &RelationshipObservation,
    ) -> Result<(), DomainError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO relationship_observations
             (id, relationship_id, run_id, source, authorization_scope, observation_state, scan_completeness, observed_at, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                obs.id,
                obs.relationship_id,
                obs.run_id,
                obs.source,
                obs.authorization_scope,
                obs.observation_state.as_str(),
                obs.scan_completeness.as_str(),
                obs.observed_at,
                obs.created_at
            ],
        )
        .map_err(map_sqlite_err)?;
        Ok(())
    }

    fn list_relationship_observations(
        &self,
        relationship_id: &str,
    ) -> Result<Vec<RelationshipObservation>, DomainError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, relationship_id, run_id, source, authorization_scope, observation_state, scan_completeness, observed_at, created_at
                 FROM relationship_observations
                 WHERE relationship_id = ?1
                 ORDER BY observed_at DESC",
            )
            .map_err(map_sqlite_err)?;
        let rows = stmt
            .query_map(params![relationship_id], row_to_rel_observation)
            .map_err(map_sqlite_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sqlite_err)
    }

    fn record_account_observation(&self, obs: &AccountObservation) -> Result<(), DomainError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO account_observations
             (id, account_id, run_id, field_name, field_value_json, source, authorization_scope, observation_state, scan_completeness, freshness_policy, observed_at, last_checked_at, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                obs.id,
                obs.account_id,
                obs.run_id,
                obs.field_name,
                obs.field_value_json,
                obs.source,
                obs.authorization_scope,
                obs.observation_state.as_str(),
                obs.scan_completeness.as_str(),
                obs.freshness_policy,
                obs.observed_at,
                obs.last_checked_at,
                obs.created_at
            ],
        )
        .map_err(map_sqlite_err)?;
        Ok(())
    }

    fn list_account_observations(
        &self,
        account_id: &str,
        field_name: &str,
    ) -> Result<Vec<AccountObservation>, DomainError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, account_id, run_id, field_name, field_value_json, source, authorization_scope, observation_state, scan_completeness, freshness_policy, observed_at, last_checked_at, created_at
                 FROM account_observations
                 WHERE account_id = ?1 AND field_name = ?2
                 ORDER BY observed_at DESC",
            )
            .map_err(map_sqlite_err)?;
        let rows = stmt
            .query_map(params![account_id, field_name], row_to_acc_observation)
            .map_err(map_sqlite_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sqlite_err)
    }
}

impl ExplorationRunRepository for Database {
    fn create_run(&self, run: &ExplorationRun) -> Result<(), DomainError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO exploration_runs
             (id, investigation_id, root_account_id, mode, max_depth, max_accounts, max_edges, requested_fields_json, budgets_json, status, started_at, ended_at, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                run.id,
                run.investigation_id,
                run.root_account_id,
                run.mode.as_str(),
                run.max_depth,
                run.max_accounts,
                run.max_edges,
                run.requested_fields_json,
                run.budgets_json,
                run.status.as_str(),
                run.started_at,
                run.ended_at,
                run.created_at
            ],
        )
        .map_err(map_sqlite_err)?;
        Ok(())
    }

    fn get_run(&self, id: &str) -> Result<Option<ExplorationRun>, DomainError> {
        let conn = self.lock_conn()?;
        conn.query_row(
            "SELECT id, investigation_id, root_account_id, mode, max_depth, max_accounts, max_edges, requested_fields_json, budgets_json, status, started_at, ended_at, created_at
             FROM exploration_runs WHERE id = ?1",
            params![id],
            row_to_run,
        )
        .optional()
        .map_err(map_sqlite_err)
    }

    fn list_runs_for_investigation(
        &self,
        investigation_id: &str,
    ) -> Result<Vec<ExplorationRun>, DomainError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, investigation_id, root_account_id, mode, max_depth, max_accounts, max_edges, requested_fields_json, budgets_json, status, started_at, ended_at, created_at
                 FROM exploration_runs
                 WHERE investigation_id = ?1
                 ORDER BY created_at DESC",
            )
            .map_err(map_sqlite_err)?;
        let rows = stmt
            .query_map(params![investigation_id], row_to_run)
            .map_err(map_sqlite_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sqlite_err)
    }

    fn update_run_status(
        &self,
        id: &str,
        status: ExplorationRunStatus,
        started_at: Option<&str>,
        ended_at: Option<&str>,
    ) -> Result<bool, DomainError> {
        let conn = self.lock_conn()?;
        let changes = conn
            .execute(
                "UPDATE exploration_runs
                 SET status = ?2, started_at = COALESCE(?3, started_at), ended_at = COALESCE(?4, ended_at)
                 WHERE id = ?1",
                params![id, status.as_str(), started_at, ended_at],
            )
            .map_err(map_sqlite_err)?;
        Ok(changes > 0)
    }

    fn add_run_member(&self, member: &ExplorationRunMember) -> Result<(), DomainError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO exploration_run_members
             (id, run_id, entity_type, entity_id, discovered_depth, inclusion_reason, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                member.id,
                member.run_id,
                member.entity_type.as_str(),
                member.entity_id,
                member.discovered_depth,
                member.inclusion_reason,
                member.created_at
            ],
        )
        .map_err(map_sqlite_err)?;
        Ok(())
    }

    fn list_run_members(&self, run_id: &str) -> Result<Vec<ExplorationRunMember>, DomainError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, run_id, entity_type, entity_id, discovered_depth, inclusion_reason, created_at
                 FROM exploration_run_members
                 WHERE run_id = ?1
                 ORDER BY discovered_depth ASC, entity_id ASC",
            )
            .map_err(map_sqlite_err)?;
        let rows = stmt
            .query_map(params![run_id], row_to_run_member)
            .map_err(map_sqlite_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sqlite_err)
    }
}

impl JobRepository for Database {
    fn enqueue_job(&self, job: &CollectionJob) -> Result<(), DomainError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO collection_jobs
             (id, run_id, idempotency_key, job_type, payload_json, state, attempt_count, max_attempts, next_eligible_at, last_error_code, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                job.id,
                job.run_id,
                job.idempotency_key,
                job.job_type,
                job.payload_json,
                job.state.as_str(),
                job.attempt_count,
                job.max_attempts,
                job.next_eligible_at,
                job.last_error_code,
                job.created_at,
                job.updated_at
            ],
        )
        .map_err(map_sqlite_err)?;
        Ok(())
    }

    fn list_eligible_jobs(
        &self,
        now_rfc3339: &str,
        limit: usize,
    ) -> Result<Vec<CollectionJob>, DomainError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, run_id, idempotency_key, job_type, payload_json, state, attempt_count, max_attempts, next_eligible_at, last_error_code, created_at, updated_at
                 FROM collection_jobs
                 WHERE state = 'queued' AND next_eligible_at <= ?1
                 ORDER BY next_eligible_at ASC
                 LIMIT ?2",
            )
            .map_err(map_sqlite_err)?;
        let rows = stmt
            .query_map(params![now_rfc3339, limit as i64], row_to_job)
            .map_err(map_sqlite_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sqlite_err)
    }

    fn list_run_jobs_by_state(
        &self,
        run_id: &str,
        states: &[CollectionJobState],
    ) -> Result<Vec<CollectionJob>, DomainError> {
        if states.is_empty() {
            return Ok(Vec::new());
        }
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, run_id, idempotency_key, job_type, payload_json, state, attempt_count, max_attempts, next_eligible_at, last_error_code, created_at, updated_at
                 FROM collection_jobs
                 WHERE run_id = ?1
                 ORDER BY created_at ASC, id ASC",
            )
            .map_err(map_sqlite_err)?;
        let rows = stmt
            .query_map(params![run_id], row_to_job)
            .map_err(map_sqlite_err)?;
        let all: Vec<CollectionJob> = rows.collect::<Result<Vec<_>, _>>().map_err(map_sqlite_err)?;
        Ok(all
            .into_iter()
            .filter(|job| states.contains(&job.state))
            .collect())
    }

    fn reclaim_running_jobs(&self, run_id: &str, now_rfc3339: &str) -> Result<usize, DomainError> {
        let conn = self.lock_conn()?;
        let changes = conn
            .execute(
                "UPDATE collection_jobs
                 SET state = 'queued', updated_at = ?2
                 WHERE run_id = ?1 AND state = 'running'",
                params![run_id, now_rfc3339],
            )
            .map_err(map_sqlite_err)?;
        Ok(changes)
    }

    fn update_job_state(
        &self,
        id: &str,
        state: CollectionJobState,
        attempt_count: i64,
        next_eligible_at: &str,
        last_error_code: Option<&str>,
        updated_at: &str,
    ) -> Result<bool, DomainError> {
        let conn = self.lock_conn()?;
        let changes = conn
            .execute(
                "UPDATE collection_jobs
                 SET state = ?2, attempt_count = ?3, next_eligible_at = ?4, last_error_code = ?5, updated_at = ?6
                 WHERE id = ?1",
                params![
                    id,
                    state.as_str(),
                    attempt_count,
                    next_eligible_at,
                    last_error_code,
                    updated_at
                ],
            )
            .map_err(map_sqlite_err)?;
        Ok(changes > 0)
    }
}

impl ConnectorCapabilityRepository for Database {
    fn upsert_capability(&self, cap: &ConnectorCapability) -> Result<(), DomainError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO connector_capabilities
             (id, connector_id, version, capabilities_json, verified_at, source_doc_url, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(connector_id, version) DO UPDATE SET
               capabilities_json = excluded.capabilities_json,
               verified_at = excluded.verified_at,
               source_doc_url = excluded.source_doc_url,
               updated_at = excluded.updated_at",
            params![
                cap.id,
                cap.connector_id,
                cap.version,
                cap.capabilities_json,
                cap.verified_at,
                cap.source_doc_url,
                cap.updated_at
            ],
        )
        .map_err(map_sqlite_err)?;
        Ok(())
    }

    fn get_capability(
        &self,
        connector_id: &str,
        version: &str,
    ) -> Result<Option<ConnectorCapability>, DomainError> {
        let conn = self.lock_conn()?;
        conn.query_row(
            "SELECT id, connector_id, version, capabilities_json, verified_at, source_doc_url, updated_at
             FROM connector_capabilities
             WHERE connector_id = ?1 AND version = ?2",
            params![connector_id, version],
            |row| {
                Ok(ConnectorCapability {
                    id: row.get(0)?,
                    connector_id: row.get(1)?,
                    version: row.get(2)?,
                    capabilities_json: row.get(3)?,
                    verified_at: row.get(4)?,
                    source_doc_url: row.get(5)?,
                    updated_at: row.get(6)?,
                })
            },
        )
        .optional()
        .map_err(map_sqlite_err)
    }
}

impl SnapshotEvidenceRepository for Database {
    fn create_snapshot(&self, snapshot: &Snapshot) -> Result<(), DomainError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO snapshots (id, investigation_id, run_id, schema_version, source_reference, summary_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                snapshot.id,
                snapshot.investigation_id,
                snapshot.run_id,
                snapshot.schema_version,
                snapshot.source_reference,
                snapshot.summary_json,
                snapshot.created_at
            ],
        )
        .map_err(map_sqlite_err)?;
        Ok(())
    }

    fn list_snapshots(&self, investigation_id: &str) -> Result<Vec<Snapshot>, DomainError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, investigation_id, run_id, schema_version, source_reference, summary_json, created_at
                 FROM snapshots WHERE investigation_id = ?1 ORDER BY created_at DESC",
            )
            .map_err(map_sqlite_err)?;
        let rows = stmt
            .query_map(params![investigation_id], |row| {
                Ok(Snapshot {
                    id: row.get(0)?,
                    investigation_id: row.get(1)?,
                    run_id: row.get(2)?,
                    schema_version: row.get(3)?,
                    source_reference: row.get(4)?,
                    summary_json: row.get(5)?,
                    created_at: row.get(6)?,
                })
            })
            .map_err(map_sqlite_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sqlite_err)
    }

    fn add_evidence_item(&self, item: &EvidenceItem) -> Result<(), DomainError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO evidence_items (id, investigation_id, snapshot_id, item_type, content_hash, source_uri, custody_notes, observed_at, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                item.id,
                item.investigation_id,
                item.snapshot_id,
                item.item_type,
                item.content_hash,
                item.source_uri,
                item.custody_notes,
                item.observed_at,
                item.created_at
            ],
        )
        .map_err(map_sqlite_err)?;
        Ok(())
    }

    fn list_evidence_items(
        &self,
        investigation_id: &str,
    ) -> Result<Vec<EvidenceItem>, DomainError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, investigation_id, snapshot_id, item_type, content_hash, source_uri, custody_notes, observed_at, created_at
                 FROM evidence_items WHERE investigation_id = ?1 ORDER BY observed_at DESC",
            )
            .map_err(map_sqlite_err)?;
        let rows = stmt
            .query_map(params![investigation_id], |row| {
                Ok(EvidenceItem {
                    id: row.get(0)?,
                    investigation_id: row.get(1)?,
                    snapshot_id: row.get(2)?,
                    item_type: row.get(3)?,
                    content_hash: row.get(4)?,
                    source_uri: row.get(5)?,
                    custody_notes: row.get(6)?,
                    observed_at: row.get(7)?,
                    created_at: row.get(8)?,
                })
            })
            .map_err(map_sqlite_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sqlite_err)
    }
}

impl AuditRepository for Database {
    fn record_audit_event(&self, event: &AuditEvent) -> Result<(), DomainError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO audit_events (id, actor, action, target_type, target_id, details_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                event.id,
                event.actor,
                event.action,
                event.target_type,
                event.target_id,
                event.details_json,
                event.created_at
            ],
        )
        .map_err(map_sqlite_err)?;
        Ok(())
    }

    fn list_audit_events(&self, limit: usize) -> Result<Vec<AuditEvent>, DomainError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, actor, action, target_type, target_id, details_json, created_at
                 FROM audit_events ORDER BY created_at DESC LIMIT ?1",
            )
            .map_err(map_sqlite_err)?;
        let rows = stmt
            .query_map(params![limit as i64], |row| {
                Ok(AuditEvent {
                    id: row.get(0)?,
                    actor: row.get(1)?,
                    action: row.get(2)?,
                    target_type: row.get(3)?,
                    target_id: row.get(4)?,
                    details_json: row.get(5)?,
                    created_at: row.get(6)?,
                })
            })
            .map_err(map_sqlite_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sqlite_err)
    }
}

impl ArchiveRepository for Database {
    fn record_archive(&self, archive: &ArchiveRecord) -> Result<(), DomainError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO archives (id, investigation_id, file_path, format_version, checksum, manifest_json, restore_status, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                archive.id,
                archive.investigation_id,
                archive.file_path,
                archive.format_version,
                archive.checksum,
                archive.manifest_json,
                archive.restore_status.as_str(),
                archive.created_at
            ],
        )
        .map_err(map_sqlite_err)?;
        Ok(())
    }

    fn list_archives(&self, investigation_id: &str) -> Result<Vec<ArchiveRecord>, DomainError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, investigation_id, file_path, format_version, checksum, manifest_json, restore_status, created_at
                 FROM archives WHERE investigation_id = ?1 ORDER BY created_at DESC",
            )
            .map_err(map_sqlite_err)?;
        let rows = stmt
            .query_map(params![investigation_id], |row| {
                let status_str: String = row.get(6)?;
                Ok(ArchiveRecord {
                    id: row.get(0)?,
                    investigation_id: row.get(1)?,
                    file_path: row.get(2)?,
                    format_version: row.get(3)?,
                    checksum: row.get(4)?,
                    manifest_json: row.get(5)?,
                    restore_status: ArchiveRestoreStatus::from_str(&status_str)
                        .ok_or_else(enum_err)?,
                    created_at: row.get(7)?,
                })
            })
            .map_err(map_sqlite_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sqlite_err)
    }

    fn update_archive_status(
        &self,
        id: &str,
        status: ArchiveRestoreStatus,
    ) -> Result<bool, DomainError> {
        let conn = self.lock_conn()?;
        let changes = conn
            .execute(
                "UPDATE archives SET restore_status = ?2 WHERE id = ?1",
                params![id, status.as_str()],
            )
            .map_err(map_sqlite_err)?;
        Ok(changes > 0)
    }
}

impl SettingsRepository for Database {
    fn set_setting(&self, setting: &AppSetting) -> Result<(), DomainError> {
        validate_setting_key(&setting.key)?;
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO app_settings (key, value_json, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET
               value_json = excluded.value_json,
               updated_at = excluded.updated_at",
            params![setting.key, setting.value_json, setting.updated_at],
        )
        .map_err(map_sqlite_err)?;
        Ok(())
    }

    fn get_setting(&self, key: &str) -> Result<Option<AppSetting>, DomainError> {
        validate_setting_key(key)?;
        let conn = self.lock_conn()?;
        conn.query_row(
            "SELECT key, value_json, updated_at FROM app_settings WHERE key = ?1",
            params![key],
            |row| {
                Ok(AppSetting {
                    key: row.get(0)?,
                    value_json: row.get(1)?,
                    updated_at: row.get(2)?,
                })
            },
        )
        .optional()
        .map_err(map_sqlite_err)
    }
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredAccountRecord {
    pub account: Account,
    pub discovered_depth: i64,
    pub relationship_type: String,
    pub source: String,
    pub observation_state: String,
    pub scan_completeness: String,
    pub observed_at: String,
    pub is_synthetic: bool,
}

impl Database {
    /// Lists audit events scoped to a single investigation.
    pub fn list_audit_events_for_investigation(
        &self,
        investigation_id: &str,
        limit: usize,
    ) -> Result<Vec<AuditEvent>, DomainError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, actor, action, target_type, target_id, details_json, created_at
                 FROM audit_events
                 WHERE target_type = 'investigation' AND target_id = ?1
                 ORDER BY created_at DESC
                 LIMIT ?2",
            )
            .map_err(map_sqlite_err)?;
        let rows = stmt
            .query_map(params![investigation_id, limit as i64], |row| {
                Ok(AuditEvent {
                    id: row.get(0)?,
                    actor: row.get(1)?,
                    action: row.get(2)?,
                    target_type: row.get(3)?,
                    target_id: row.get(4)?,
                    details_json: row.get(5)?,
                    created_at: row.get(6)?,
                })
            })
            .map_err(map_sqlite_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sqlite_err)
    }

    /// Lists all `exploration_runs` currently marked `running` (used on startup to reclaim stale jobs).
    pub fn list_running_runs(&self) -> Result<Vec<ExplorationRun>, DomainError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, investigation_id, root_account_id, mode, max_depth, max_accounts, max_edges, requested_fields_json, budgets_json, status, started_at, ended_at, created_at
                 FROM exploration_runs
                 WHERE status = 'running'
                 ORDER BY created_at ASC",
            )
            .map_err(map_sqlite_err)?;
        let rows = stmt.query_map([], row_to_run).map_err(map_sqlite_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sqlite_err)
    }

    /// Lists discovered accounts (depth > 0) for a specific investigation with provenance and observation state.
    pub fn list_discovered_accounts_for_investigation(
        &self,
        investigation_id: &str,
    ) -> Result<Vec<DiscoveredAccountRecord>, DomainError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT a.id, a.platform, a.platform_account_id, a.canonical_key,
                        a.primary_handle, a.display_name, a.created_at, a.updated_at,
                        MIN(erm.discovered_depth) AS min_depth,
                        COALESCE((
                            SELECT r.relationship_type
                            FROM relationships r
                            WHERE r.target_account_id = a.id OR r.source_account_id = a.id
                            ORDER BY r.created_at DESC
                            LIMIT 1
                        ), 'related') AS rel_type,
                        COALESCE((
                            SELECT ro.source
                            FROM relationship_observations ro
                            INNER JOIN relationships r ON r.id = ro.relationship_id
                            INNER JOIN exploration_runs er2 ON er2.id = ro.run_id
                            WHERE er2.investigation_id = ?1
                              AND (r.target_account_id = a.id OR r.source_account_id = a.id)
                            ORDER BY ro.observed_at DESC
                            LIMIT 1
                        ), 'local_record') AS obs_source,
                        COALESCE((
                            SELECT ro.observation_state
                            FROM relationship_observations ro
                            INNER JOIN relationships r ON r.id = ro.relationship_id
                            INNER JOIN exploration_runs er2 ON er2.id = ro.run_id
                            WHERE er2.investigation_id = ?1
                              AND (r.target_account_id = a.id OR r.source_account_id = a.id)
                            ORDER BY ro.observed_at DESC
                            LIMIT 1
                        ), 'unverified') AS obs_state,
                        COALESCE((
                            SELECT ro.scan_completeness
                            FROM relationship_observations ro
                            INNER JOIN relationships r ON r.id = ro.relationship_id
                            INNER JOIN exploration_runs er2 ON er2.id = ro.run_id
                            WHERE er2.investigation_id = ?1
                              AND (r.target_account_id = a.id OR r.source_account_id = a.id)
                            ORDER BY ro.observed_at DESC
                            LIMIT 1
                        ), 'partial') AS obs_completeness,
                        COALESCE((
                            SELECT ro.observed_at
                            FROM relationship_observations ro
                            INNER JOIN relationships r ON r.id = ro.relationship_id
                            INNER JOIN exploration_runs er2 ON er2.id = ro.run_id
                            WHERE er2.investigation_id = ?1
                              AND (r.target_account_id = a.id OR r.source_account_id = a.id)
                            ORDER BY ro.observed_at DESC
                            LIMIT 1
                        ), a.updated_at) AS obs_at
                 FROM exploration_run_members erm
                 INNER JOIN exploration_runs er ON er.id = erm.run_id
                 INNER JOIN accounts a ON a.id = erm.entity_id
                 WHERE er.investigation_id = ?1
                   AND erm.entity_type = 'account'
                   AND erm.discovered_depth > 0
                 GROUP BY a.id
                 ORDER BY min_depth ASC, a.created_at ASC",
            )
            .map_err(map_sqlite_err)?;

        let rows = stmt
            .query_map(params![investigation_id], |row| {
                let account = row_to_account(row)?;
                let discovered_depth: i64 = row.get(8)?;
                let relationship_type: String = row.get(9)?;
                let source: String = row.get(10)?;
                let observation_state: String = row.get(11)?;
                let scan_completeness: String = row.get(12)?;
                let observed_at: String = row.get(13)?;
                let is_synthetic = source.contains("synthetic");
                Ok(DiscoveredAccountRecord {
                    account,
                    discovered_depth,
                    relationship_type,
                    source,
                    observation_state,
                    scan_completeness,
                    observed_at,
                    is_synthetic,
                })
            })
            .map_err(map_sqlite_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sqlite_err)
    }
}

impl Database {
    /// The same person may arrive once by handle (typed) and once by platform id
    /// (fetched). Match either so they stay one node.
    pub fn find_account(
        &self,
        canonical_key: &str,
        platform: &str,
        platform_account_id: Option<&str>,
        handle: Option<&str>,
    ) -> Result<Option<Account>, DomainError> {
        if let Some(found) = self.get_account_by_canonical_key(canonical_key)? {
            return Ok(Some(found));
        }
        let Some(handle) = handle.map(|h| h.trim().trim_start_matches('@')) else {
            return Ok(None);
        };
        let conn = self.lock_conn()?;
        conn.query_row(
            "SELECT id, platform, platform_account_id, canonical_key, primary_handle, display_name, created_at, updated_at
             FROM accounts
             WHERE platform = lower(?1) AND lower(primary_handle) = lower(?2)
               AND (?3 IS NULL OR platform_account_id IS NULL OR platform_account_id = ?3)
             ORDER BY platform_account_id IS NULL, created_at LIMIT 1",
            params![platform, handle, platform_account_id.filter(|p| !p.is_empty())],
            row_to_account,
        )
        .optional()
        .map_err(map_sqlite_err)
    }
}
