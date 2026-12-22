use rusqlite::{params, OptionalExtension, Row};

use crate::domain::entities::{Relationship, RelationshipDirection};
use crate::domain::error::DomainError;
use crate::domain::layers::{
    AccountAnnotation, AccountSideState, ConnectionPath, DiscoveryProvenance, ExpansionStatus,
    IndependentPathGroup, InvestigationBudget, InvestigationIdentity, InvestigationMode,
    InvestigationSide, PathEdgeEvidence, PathKind, PathVerificationStatus,
};
use crate::domain::new_id;
use crate::infrastructure::database::Database;

fn map_sqlite_err(_err: rusqlite::Error) -> DomainError {
    DomainError::StorageFailure
}

fn enum_err(msg: &str) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        0,
        rusqlite::types::Type::Text,
        Box::new(std::io::Error::new(std::io::ErrorKind::InvalidData, msg)),
    )
}

fn row_to_identity(row: &Row<'_>) -> rusqlite::Result<InvestigationIdentity> {
    let role_str: String = row.get(2)?;
    Ok(InvestigationIdentity {
        id: row.get(0)?,
        investigation_id: row.get(1)?,
        role: InvestigationSide::from_str(&role_str)
            .ok_or_else(|| enum_err("invalid investigation_identities.role"))?,
        account_id: row.get(3)?,
        created_at: row.get(4)?,
    })
}

fn row_to_side_state(row: &Row<'_>) -> rusqlite::Result<AccountSideState> {
    let side_str: String = row.get(3)?;
    let status_str: String = row.get(5)?;
    let reasons_json: String = row.get(7)?;
    let reasons: Vec<String> = serde_json::from_str(&reasons_json).unwrap_or_default();
    Ok(AccountSideState {
        id: row.get(0)?,
        investigation_id: row.get(1)?,
        account_id: row.get(2)?,
        side: InvestigationSide::from_str(&side_str)
            .ok_or_else(|| enum_err("invalid investigation_account_sides.side"))?,
        min_depth: row.get(4)?,
        expansion_status: ExpansionStatus::from_str(&status_str)
            .ok_or_else(|| enum_err("invalid expansion_status"))?,
        analytical_score: row.get(6)?,
        analytical_reasons: reasons,
        last_error_code: row.get(8)?,
        discovered_at: row.get(9)?,
        expanded_at: row.get(10)?,
        updated_at: row.get(11)?,
    })
}

fn row_to_provenance(row: &Row<'_>) -> rusqlite::Result<DiscoveryProvenance> {
    let side_str: String = row.get(4)?;
    Ok(DiscoveryProvenance {
        id: row.get(0)?,
        investigation_id: row.get(1)?,
        provenance_key: row.get(2)?,
        account_id: row.get(3)?,
        side: InvestigationSide::from_str(&side_str)
            .ok_or_else(|| enum_err("invalid discovery_provenance.side"))?,
        parent_account_id: row.get(5)?,
        relationship_id: row.get(6)?,
        layer_depth: row.get(7)?,
        source: row.get(8)?,
        observed_at: row.get(9)?,
        created_at: row.get(10)?,
    })
}

fn row_to_connection_path(row: &Row<'_>) -> rusqlite::Result<ConnectionPath> {
    let kind_str: String = row.get(2)?;
    let nodes_json: String = row.get(5)?;
    let edges_json: String = row.get(6)?;
    let status_str: String = row.get(7)?;
    let nodes: Vec<String> = serde_json::from_str(&nodes_json).unwrap_or_default();
    let edges: Vec<PathEdgeEvidence> = serde_json::from_str(&edges_json).unwrap_or_default();
    Ok(ConnectionPath {
        id: row.get(0)?,
        investigation_id: row.get(1)?,
        path_kind: PathKind::from_str(&kind_str)
            .ok_or_else(|| enum_err("invalid connection_paths.path_kind"))?,
        path_hash: row.get(3)?,
        hop_count: row.get(4)?,
        nodes,
        edges,
        verification_status: PathVerificationStatus::from_str(&status_str)
            .ok_or_else(|| enum_err("invalid connection_paths.verification_status"))?,
        discovered_at: row.get(8)?,
    })
}

fn row_to_annotation(row: &Row<'_>) -> rusqlite::Result<AccountAnnotation> {
    let tags_json: String = row.get(4)?;
    let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();
    let excluded_int: i64 = row.get(6)?;
    Ok(AccountAnnotation {
        id: row.get(0)?,
        investigation_id: row.get(1)?,
        account_id: row.get(2)?,
        note: row.get(3)?,
        tags,
        user_priority: row.get(5)?,
        is_excluded: excluded_int != 0,
        updated_at: row.get(7)?,
    })
}

fn row_to_budget(row: &Row<'_>) -> rusqlite::Result<InvestigationBudget> {
    let stop_int: i64 = row.get(7)?;
    let mode_str: String = row.get(8)?;
    Ok(InvestigationBudget {
        investigation_id: row.get(0)?,
        max_target_depth: row.get(1)?,
        max_investigator_depth: row.get(2)?,
        max_accounts: row.get(3)?,
        max_expansions: row.get(4)?,
        max_requests: row.get(5)?,
        desired_path_count: row.get(6)?,
        stop_on_first_path: stop_int != 0,
        mode: InvestigationMode::from_str(&mode_str)
            .ok_or_else(|| enum_err("invalid investigation_budgets.mode"))?,
        updated_at: row.get(9)?,
    })
}

fn row_to_relationship_local(row: &Row<'_>) -> rusqlite::Result<Relationship> {
    let dir_str: String = row.get(4)?;
    Ok(Relationship {
        id: row.get(0)?,
        source_account_id: row.get(1)?,
        target_account_id: row.get(2)?,
        relationship_type: row.get(3)?,
        direction: RelationshipDirection::from_str(&dir_str)
            .ok_or_else(|| enum_err("invalid relationships.direction"))?,
        canonical_key: row.get(5)?,
        first_seen_at: row.get(6)?,
        last_seen_at: row.get(7)?,
        last_checked_at: row.get(8)?,
        created_at: row.get(9)?,
    })
}

impl Database {
    pub fn upsert_investigation_identity(
        &self,
        identity: &InvestigationIdentity,
    ) -> Result<(), DomainError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO investigation_identities (id, investigation_id, role, account_id, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(investigation_id, role) DO UPDATE SET
                account_id = excluded.account_id",
            params![
                identity.id,
                identity.investigation_id,
                identity.role.as_str(),
                identity.account_id,
                identity.created_at,
            ],
        )
        .map_err(map_sqlite_err)?;
        Ok(())
    }

    pub fn list_investigation_identities(
        &self,
        investigation_id: &str,
    ) -> Result<Vec<InvestigationIdentity>, DomainError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, investigation_id, role, account_id, created_at
                 FROM investigation_identities
                 WHERE investigation_id = ?1
                 ORDER BY role ASC, created_at ASC",
            )
            .map_err(map_sqlite_err)?;
        let rows = stmt
            .query_map(params![investigation_id], row_to_identity)
            .map_err(map_sqlite_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sqlite_err)
    }

    pub fn upsert_investigation_budget(
        &self,
        budget: &InvestigationBudget,
    ) -> Result<(), DomainError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO investigation_budgets (
                investigation_id, max_target_depth, max_investigator_depth, max_accounts,
                max_expansions, max_requests, desired_path_count, stop_on_first_path, mode, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(investigation_id) DO UPDATE SET
                max_target_depth = excluded.max_target_depth,
                max_investigator_depth = excluded.max_investigator_depth,
                max_accounts = excluded.max_accounts,
                max_expansions = excluded.max_expansions,
                max_requests = excluded.max_requests,
                desired_path_count = excluded.desired_path_count,
                stop_on_first_path = excluded.stop_on_first_path,
                mode = excluded.mode,
                updated_at = excluded.updated_at",
            params![
                budget.investigation_id,
                budget.max_target_depth,
                budget.max_investigator_depth,
                budget.max_accounts,
                budget.max_expansions,
                budget.max_requests,
                budget.desired_path_count,
                if budget.stop_on_first_path { 1 } else { 0 },
                budget.mode.as_str(),
                budget.updated_at,
            ],
        )
        .map_err(map_sqlite_err)?;
        Ok(())
    }

    pub fn get_investigation_budget(
        &self,
        investigation_id: &str,
    ) -> Result<Option<InvestigationBudget>, DomainError> {
        let conn = self.lock_conn()?;
        conn.query_row(
            "SELECT investigation_id, max_target_depth, max_investigator_depth, max_accounts,
                    max_expansions, max_requests, desired_path_count, stop_on_first_path, mode, updated_at
             FROM investigation_budgets
             WHERE investigation_id = ?1",
            params![investigation_id],
            row_to_budget,
        )
        .optional()
        .map_err(map_sqlite_err)
    }

    pub fn upsert_account_side_state(&self, state: &AccountSideState) -> Result<(), DomainError> {
        let reasons_json = serde_json::to_string(&state.analytical_reasons)
            .map_err(|_| DomainError::StorageFailure)?;
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO investigation_account_sides (
                id, investigation_id, account_id, side, min_depth, expansion_status,
                analytical_score, analytical_reasons_json, last_error_code,
                discovered_at, expanded_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(investigation_id, account_id, side) DO UPDATE SET
                min_depth = MIN(investigation_account_sides.min_depth, excluded.min_depth),
                expansion_status = excluded.expansion_status,
                analytical_score = excluded.analytical_score,
                analytical_reasons_json = excluded.analytical_reasons_json,
                last_error_code = excluded.last_error_code,
                expanded_at = COALESCE(excluded.expanded_at, investigation_account_sides.expanded_at),
                updated_at = excluded.updated_at",
            params![
                state.id,
                state.investigation_id,
                state.account_id,
                state.side.as_str(),
                state.min_depth,
                state.expansion_status.as_str(),
                state.analytical_score,
                reasons_json,
                state.last_error_code,
                state.discovered_at,
                state.expanded_at,
                state.updated_at,
            ],
        )
        .map_err(map_sqlite_err)?;
        Ok(())
    }

    pub fn get_account_side_state(
        &self,
        investigation_id: &str,
        account_id: &str,
        side: InvestigationSide,
    ) -> Result<Option<AccountSideState>, DomainError> {
        let conn = self.lock_conn()?;
        conn.query_row(
            "SELECT id, investigation_id, account_id, side, min_depth, expansion_status,
                    analytical_score, analytical_reasons_json, last_error_code,
                    discovered_at, expanded_at, updated_at
             FROM investigation_account_sides
             WHERE investigation_id = ?1 AND account_id = ?2 AND side = ?3",
            params![investigation_id, account_id, side.as_str()],
            row_to_side_state,
        )
        .optional()
        .map_err(map_sqlite_err)
    }

    pub fn list_account_side_states(
        &self,
        investigation_id: &str,
        side: Option<InvestigationSide>,
    ) -> Result<Vec<AccountSideState>, DomainError> {
        let conn = self.lock_conn()?;
        let mut results = Vec::new();
        if let Some(s) = side {
            let mut stmt = conn
                .prepare(
                    "SELECT id, investigation_id, account_id, side, min_depth, expansion_status,
                            analytical_score, analytical_reasons_json, last_error_code,
                            discovered_at, expanded_at, updated_at
                     FROM investigation_account_sides
                     WHERE investigation_id = ?1 AND side = ?2
                     ORDER BY analytical_score DESC, min_depth ASC, account_id ASC",
                )
                .map_err(map_sqlite_err)?;
            let rows = stmt
                .query_map(params![investigation_id, s.as_str()], row_to_side_state)
                .map_err(map_sqlite_err)?;
            for row in rows {
                results.push(row.map_err(map_sqlite_err)?);
            }
        } else {
            let mut stmt = conn
                .prepare(
                    "SELECT id, investigation_id, account_id, side, min_depth, expansion_status,
                            analytical_score, analytical_reasons_json, last_error_code,
                            discovered_at, expanded_at, updated_at
                     FROM investigation_account_sides
                     WHERE investigation_id = ?1
                     ORDER BY analytical_score DESC, min_depth ASC, account_id ASC",
                )
                .map_err(map_sqlite_err)?;
            let rows = stmt
                .query_map(params![investigation_id], row_to_side_state)
                .map_err(map_sqlite_err)?;
            for row in rows {
                results.push(row.map_err(map_sqlite_err)?);
            }
        }
        Ok(results)
    }

    pub fn count_distinct_investigation_accounts(
        &self,
        investigation_id: &str,
    ) -> Result<i64, DomainError> {
        let conn = self.lock_conn()?;
        conn.query_row(
            "SELECT COUNT(DISTINCT account_id) FROM investigation_account_sides WHERE investigation_id = ?1",
            params![investigation_id],
            |r| r.get(0),
        )
        .map_err(map_sqlite_err)
    }

    pub fn count_expanded_sides(&self, investigation_id: &str) -> Result<i64, DomainError> {
        let conn = self.lock_conn()?;
        conn.query_row(
            "SELECT COUNT(*) FROM investigation_account_sides
             WHERE investigation_id = ?1 AND expansion_status IN ('expanded', 'partially_expanded')",
            params![investigation_id],
            |r| r.get(0),
        )
        .map_err(map_sqlite_err)
    }

    pub fn record_discovery_provenance(
        &self,
        prov: &DiscoveryProvenance,
    ) -> Result<bool, DomainError> {
        let conn = self.lock_conn()?;
        let affected = conn
            .execute(
                "INSERT OR IGNORE INTO discovery_provenance (
                    id, investigation_id, provenance_key, account_id, side,
                    parent_account_id, relationship_id, layer_depth, source, observed_at, created_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    prov.id,
                    prov.investigation_id,
                    prov.provenance_key,
                    prov.account_id,
                    prov.side.as_str(),
                    prov.parent_account_id,
                    prov.relationship_id,
                    prov.layer_depth,
                    prov.source,
                    prov.observed_at,
                    prov.created_at,
                ],
            )
            .map_err(map_sqlite_err)?;
        Ok(affected > 0)
    }

    pub fn list_discovery_provenance_for_account(
        &self,
        investigation_id: &str,
        account_id: &str,
    ) -> Result<Vec<DiscoveryProvenance>, DomainError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, investigation_id, provenance_key, account_id, side,
                        parent_account_id, relationship_id, layer_depth, source, observed_at, created_at
                 FROM discovery_provenance
                 WHERE investigation_id = ?1 AND account_id = ?2
                 ORDER BY layer_depth ASC, created_at ASC",
            )
            .map_err(map_sqlite_err)?;
        let rows = stmt
            .query_map(params![investigation_id, account_id], row_to_provenance)
            .map_err(map_sqlite_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sqlite_err)
    }

    pub fn count_provenance_for_account_side(
        &self,
        investigation_id: &str,
        account_id: &str,
        side: InvestigationSide,
    ) -> Result<usize, DomainError> {
        let conn = self.lock_conn()?;
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM discovery_provenance
                 WHERE investigation_id = ?1 AND account_id = ?2 AND side = ?3",
                params![investigation_id, account_id, side.as_str()],
                |r| r.get(0),
            )
            .map_err(map_sqlite_err)?;
        Ok(count.max(0) as usize)
    }

    pub fn upsert_connection_path(
        &self,
        path: &ConnectionPath,
    ) -> Result<ConnectionPath, DomainError> {
        let nodes_json =
            serde_json::to_string(&path.nodes).map_err(|_| DomainError::StorageFailure)?;
        let edges_json =
            serde_json::to_string(&path.edges).map_err(|_| DomainError::StorageFailure)?;
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO connection_paths (
                id, investigation_id, path_kind, path_hash, hop_count,
                nodes_json, edges_json, verification_status, discovered_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(investigation_id, path_hash) DO UPDATE SET
                edges_json = excluded.edges_json,
                verification_status = excluded.verification_status",
            params![
                path.id,
                path.investigation_id,
                path.path_kind.as_str(),
                path.path_hash,
                path.hop_count,
                nodes_json,
                edges_json,
                path.verification_status.as_str(),
                path.discovered_at,
            ],
        )
        .map_err(map_sqlite_err)?;
        conn.query_row(
            "SELECT id, investigation_id, path_kind, path_hash, hop_count,
                    nodes_json, edges_json, verification_status, discovered_at
             FROM connection_paths
             WHERE investigation_id = ?1 AND path_kind = ?2 AND path_hash = ?3",
            params![path.investigation_id, path.path_kind.as_str(), path.path_hash],
            row_to_connection_path,
        )
        .map_err(map_sqlite_err)
    }

    pub fn list_connection_paths(
        &self,
        investigation_id: &str,
        path_kind: Option<PathKind>,
    ) -> Result<Vec<ConnectionPath>, DomainError> {
        let conn = self.lock_conn()?;
        let mut results = Vec::new();
        if let Some(kind) = path_kind {
            let mut stmt = conn
                .prepare(
                    "SELECT id, investigation_id, path_kind, path_hash, hop_count,
                            nodes_json, edges_json, verification_status, discovered_at
                     FROM connection_paths
                     WHERE investigation_id = ?1 AND path_kind = ?2
                     ORDER BY hop_count ASC, discovered_at ASC",
                )
                .map_err(map_sqlite_err)?;
            let rows = stmt
                .query_map(params![investigation_id, kind.as_str()], row_to_connection_path)
                .map_err(map_sqlite_err)?;
            for row in rows {
                results.push(row.map_err(map_sqlite_err)?);
            }
        } else {
            let mut stmt = conn
                .prepare(
                    "SELECT id, investigation_id, path_kind, path_hash, hop_count,
                            nodes_json, edges_json, verification_status, discovered_at
                     FROM connection_paths
                     WHERE investigation_id = ?1
                     ORDER BY path_kind ASC, hop_count ASC, discovered_at ASC",
                )
                .map_err(map_sqlite_err)?;
            let rows = stmt
                .query_map(params![investigation_id], row_to_connection_path)
                .map_err(map_sqlite_err)?;
            for row in rows {
                results.push(row.map_err(map_sqlite_err)?);
            }
        }
        Ok(results)
    }

    pub fn replace_independent_path_groups(
        &self,
        investigation_id: &str,
        path_kind: PathKind,
        groups: &[(i64, Vec<String>)],
        computed_at: &str,
    ) -> Result<Vec<IndependentPathGroup>, DomainError> {
        let mut conn = self.lock_conn()?;
        let tx = conn.transaction().map_err(map_sqlite_err)?;
        tx.execute(
            "DELETE FROM independent_path_groups WHERE investigation_id = ?1 AND path_kind = ?2",
            params![investigation_id, path_kind.as_str()],
        )
        .map_err(map_sqlite_err)?;

        let mut stored = Vec::with_capacity(groups.len());
        for (rank, path_ids) in groups {
            let group_id = new_id();
            tx.execute(
                "INSERT INTO independent_path_groups (
                    id, investigation_id, path_kind, group_rank, path_count, computed_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    group_id,
                    investigation_id,
                    path_kind.as_str(),
                    rank,
                    path_ids.len() as i64,
                    computed_at,
                ],
            )
            .map_err(map_sqlite_err)?;
            for pid in path_ids {
                tx.execute(
                    "INSERT INTO independent_path_group_members (group_id, path_id) VALUES (?1, ?2)",
                    params![group_id, pid],
                )
                .map_err(map_sqlite_err)?;
            }
            stored.push(IndependentPathGroup {
                id: group_id,
                investigation_id: investigation_id.to_string(),
                path_kind,
                group_rank: *rank,
                path_count: path_ids.len() as i64,
                path_ids: path_ids.clone(),
                computed_at: computed_at.to_string(),
            });
        }
        tx.commit().map_err(map_sqlite_err)?;
        Ok(stored)
    }

    pub fn list_independent_path_groups(
        &self,
        investigation_id: &str,
        path_kind: Option<PathKind>,
    ) -> Result<Vec<IndependentPathGroup>, DomainError> {
        let conn = self.lock_conn()?;
        let mut groups = Vec::new();
        let mut raw_groups: Vec<(String, PathKind, i64, i64, String)> = Vec::new();

        if let Some(kind) = path_kind {
            let mut stmt = conn
                .prepare(
                    "SELECT id, path_kind, group_rank, path_count, computed_at
                     FROM independent_path_groups
                     WHERE investigation_id = ?1 AND path_kind = ?2
                     ORDER BY group_rank ASC",
                )
                .map_err(map_sqlite_err)?;
            let rows = stmt
                .query_map(params![investigation_id, kind.as_str()], |r| {
                    let ks: String = r.get(1)?;
                    Ok((
                        r.get(0)?,
                        PathKind::from_str(&ks).ok_or_else(|| enum_err("invalid path_kind"))?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                    ))
                })
                .map_err(map_sqlite_err)?;
            for r in rows {
                raw_groups.push(r.map_err(map_sqlite_err)?);
            }
        } else {
            let mut stmt = conn
                .prepare(
                    "SELECT id, path_kind, group_rank, path_count, computed_at
                     FROM independent_path_groups
                     WHERE investigation_id = ?1
                     ORDER BY path_kind ASC, group_rank ASC",
                )
                .map_err(map_sqlite_err)?;
            let rows = stmt
                .query_map(params![investigation_id], |r| {
                    let ks: String = r.get(1)?;
                    Ok((
                        r.get(0)?,
                        PathKind::from_str(&ks).ok_or_else(|| enum_err("invalid path_kind"))?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                    ))
                })
                .map_err(map_sqlite_err)?;
            for r in rows {
                raw_groups.push(r.map_err(map_sqlite_err)?);
            }
        }

        let mut member_stmt = conn
            .prepare("SELECT path_id FROM independent_path_group_members WHERE group_id = ?1 ORDER BY path_id ASC")
            .map_err(map_sqlite_err)?;

        for (id, pk, group_rank, path_count, computed_at) in raw_groups {
            let pid_rows = member_stmt
                .query_map(params![id], |r| r.get::<_, String>(0))
                .map_err(map_sqlite_err)?;
            let path_ids = pid_rows
                .collect::<Result<Vec<_>, _>>()
                .map_err(map_sqlite_err)?;
            groups.push(IndependentPathGroup {
                id,
                investigation_id: investigation_id.to_string(),
                path_kind: pk,
                group_rank,
                path_count,
                path_ids,
                computed_at,
            });
        }

        Ok(groups)
    }

    pub fn upsert_account_annotation(&self, ann: &AccountAnnotation) -> Result<(), DomainError> {
        let tags_json =
            serde_json::to_string(&ann.tags).map_err(|_| DomainError::StorageFailure)?;
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO account_annotations (
                id, investigation_id, account_id, note, tags_json, user_priority, is_excluded, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(investigation_id, account_id) DO UPDATE SET
                note = excluded.note,
                tags_json = excluded.tags_json,
                user_priority = excluded.user_priority,
                is_excluded = excluded.is_excluded,
                updated_at = excluded.updated_at",
            params![
                ann.id,
                ann.investigation_id,
                ann.account_id,
                ann.note,
                tags_json,
                ann.user_priority,
                if ann.is_excluded { 1 } else { 0 },
                ann.updated_at,
            ],
        )
        .map_err(map_sqlite_err)?;
        Ok(())
    }

    pub fn get_account_annotation(
        &self,
        investigation_id: &str,
        account_id: &str,
    ) -> Result<Option<AccountAnnotation>, DomainError> {
        let conn = self.lock_conn()?;
        conn.query_row(
            "SELECT id, investigation_id, account_id, note, tags_json, user_priority, is_excluded, updated_at
             FROM account_annotations
             WHERE investigation_id = ?1 AND account_id = ?2",
            params![investigation_id, account_id],
            row_to_annotation,
        )
        .optional()
        .map_err(map_sqlite_err)
    }

    pub fn list_relationships_involving_accounts(
        &self,
        account_ids: &[String],
    ) -> Result<Vec<Relationship>, DomainError> {
        if account_ids.is_empty() {
            return Ok(Vec::new());
        }
        let conn = self.lock_conn()?;
        let placeholders: Vec<String> = (1..=account_ids.len()).map(|i| format!("?{i}")).collect();
        let in_clause = placeholders.join(", ");
        let sql = format!(
            "SELECT id, source_account_id, target_account_id, relationship_type, direction,
                    canonical_key, first_seen_at, last_seen_at, last_checked_at, created_at
             FROM relationships
             WHERE source_account_id IN ({in_clause}) OR target_account_id IN ({in_clause})
             ORDER BY created_at ASC, id ASC"
        );
        let mut stmt = conn.prepare(&sql).map_err(map_sqlite_err)?;
        let params_refs: Vec<&dyn rusqlite::ToSql> =
            account_ids.iter().map(|s| s as &dyn rusqlite::ToSql).collect();
        let rows = stmt
            .query_map(params_refs.as_slice(), row_to_relationship_local)
            .map_err(map_sqlite_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sqlite_err)
    }

    pub fn list_investigations_for_account(
        &self,
        account_id: &str,
    ) -> Result<Vec<String>, DomainError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT DISTINCT investigation_id FROM (
                    SELECT investigation_id FROM investigation_account_sides WHERE account_id = ?1
                    UNION
                    SELECT investigation_id FROM investigation_identities WHERE account_id = ?1
                 ) ORDER BY investigation_id ASC",
            )
            .map_err(map_sqlite_err)?;
        let rows = stmt
            .query_map(params![account_id], |r| r.get::<_, String>(0))
            .map_err(map_sqlite_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_sqlite_err)
    }
}
