use std::collections::HashSet;

use crate::domain::discovery::FixedClock;
use crate::domain::entities::{
    Account, ObservationState, Relationship, RelationshipDirection, RelationshipObservation,
    ScanCompleteness,
};
use crate::domain::error::DomainError;
use crate::domain::layers::{
    deterministic_provenance_key, AccountSideState, BidirectionalLayersEngine,
    DiscoveryProvenance, ExpansionStatus, InvestigationBudget, InvestigationSide,
    LayersDashboardDto, OfficialExportFileInput, OfficialExportIngestSummary, PathKind,
};
use crate::domain::repositories::{
    AccountRepository, ObservationRepository, RelationshipRepository,
};
use crate::domain::{canonical_relationship_key, new_id};
use crate::infrastructure::connectors::{
    ExportAdapter, ExportFileInput, InstagramExportAdapter, TikTokExportAdapter,
};
use crate::infrastructure::database::Database;

pub fn build_layers_dashboard(
    db: &Database,
    investigation_id: &str,
    now_rfc3339: &str,
) -> Result<LayersDashboardDto, DomainError> {
    let identities = db.list_investigation_identities(investigation_id)?;
    let budget = db
        .get_investigation_budget(investigation_id)?
        .unwrap_or_else(|| InvestigationBudget::default_for(investigation_id, now_rfc3339));

    let target_side_states =
        db.list_account_side_states(investigation_id, Some(InvestigationSide::Target))?;
    let investigator_side_states =
        db.list_account_side_states(investigation_id, Some(InvestigationSide::Investigator))?;

    let directed_paths = db.list_connection_paths(investigation_id, Some(PathKind::Directed))?;
    let proximity_paths =
        db.list_connection_paths(investigation_id, Some(PathKind::UndirectedProximity))?;
    let independent_groups = db.list_independent_path_groups(investigation_id, None)?;

    let total_discovered_accounts = db.count_distinct_investigation_accounts(investigation_id)?;

    let all_account_ids: Vec<String> = target_side_states
        .iter()
        .chain(investigator_side_states.iter())
        .map(|s| s.account_id.clone())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let total_relationships = db
        .list_relationships_involving_accounts(&all_account_ids)?
        .len();
    let mut handles = std::collections::HashMap::new();
    for id in &all_account_ids {
        if let Some(handle) = db.get_account(id)?.and_then(|a| a.primary_handle) {
            handles.insert(id.clone(), handle);
        }
    }

    let max_target_depth_reached = target_side_states
        .iter()
        .map(|s| s.min_depth)
        .max()
        .unwrap_or(0);
    let max_investigator_depth_reached = investigator_side_states
        .iter()
        .map(|s| s.min_depth)
        .max()
        .unwrap_or(0);

    let pending_count = target_side_states
        .iter()
        .chain(investigator_side_states.iter())
        .filter(|s| s.expansion_status.is_expandable())
        .count();
    let expanded_count = target_side_states
        .iter()
        .chain(investigator_side_states.iter())
        .filter(|s| {
            matches!(
                s.expansion_status,
                ExpansionStatus::Expanded | ExpansionStatus::PartiallyExpanded
            )
        })
        .count();

    Ok(LayersDashboardDto {
        investigation_id: investigation_id.to_string(),
        identities,
        budget,
        target_side_states,
        investigator_side_states,
        directed_paths,
        proximity_paths,
        independent_groups,
        total_discovered_accounts,
        total_relationships,
        max_target_depth_reached,
        max_investigator_depth_reached,
        pending_count,
        expanded_count,
        handles,
    })
}

pub fn ingest_official_export_into_layers(
    db: &Database,
    investigation_id: &str,
    platform: &str,
    root_account_id: &str,
    side: InvestigationSide,
    files: &[OfficialExportFileInput],
    now_rfc3339: &str,
    freshness_window_seconds: i64,
) -> Result<OfficialExportIngestSummary, DomainError> {
    let root_account = db
        .get_account(root_account_id)?
        .ok_or(DomainError::NotFound)?;
    let root_handle = root_account
        .primary_handle
        .as_deref()
        .unwrap_or(&root_account.id);

    let export_inputs: Vec<ExportFileInput> = files
        .iter()
        .map(|f| ExportFileInput {
            file_name: f.file_name.clone(),
            content: f.content.as_bytes().to_vec(),
        })
        .collect();

    let norm_platform = platform.trim().to_ascii_lowercase();
    let parsed = match norm_platform.as_str() {
        "instagram" => InstagramExportAdapter
            .parse_export(
                root_handle,
                root_account.platform_account_id.as_deref(),
                &export_inputs,
                now_rfc3339,
            )
            .map_err(|_| DomainError::InvalidInput {
                reason: "failed to parse Instagram official export",
            })?,
        "tiktok" => TikTokExportAdapter
            .parse_export(
                root_handle,
                root_account.platform_account_id.as_deref(),
                &export_inputs,
                now_rfc3339,
            )
            .map_err(|_| DomainError::InvalidInput {
                reason: "failed to parse TikTok official export",
            })?,
        _ => {
            return Err(DomainError::InvalidInput {
                reason: "unsupported export platform",
            })
        }
    };

    let root_side = db.get_account_side_state(investigation_id, root_account_id, side)?;
    let root_depth = root_side.as_ref().map_or(0, |s| s.min_depth);

    let mut records_ingested = 0usize;
    let completeness = if parsed.report.is_partial {
        ScanCompleteness::Partial
    } else {
        ScanCompleteness::Complete
    };

    for edge in &parsed.edges {
        let src_existing = db.get_account_by_canonical_key(&edge.source_canonical_key)?;
        let src_acc = db.upsert_account(&Account {
            id: src_existing.map_or_else(new_id, |a| a.id),
            platform: edge.source_platform.clone(),
            platform_account_id: edge.source_account_id.clone(),
            canonical_key: edge.source_canonical_key.clone(),
            primary_handle: Some(edge.source_handle.clone()),
            display_name: Some(edge.source_handle.clone()),
            created_at: now_rfc3339.to_string(),
            updated_at: now_rfc3339.to_string(),
        })?;

        let dst_existing = db.get_account_by_canonical_key(&edge.target_canonical_key)?;
        let dst_acc = db.upsert_account(&Account {
            id: dst_existing.map_or_else(new_id, |a| a.id),
            platform: edge.target_platform.clone(),
            platform_account_id: edge.target_account_id.clone(),
            canonical_key: edge.target_canonical_key.clone(),
            primary_handle: Some(edge.target_handle.clone()),
            display_name: Some(edge.target_handle.clone()),
            created_at: now_rfc3339.to_string(),
            updated_at: now_rfc3339.to_string(),
        })?;

        let rel_key = canonical_relationship_key(
            &src_acc.id,
            &dst_acc.id,
            &edge.relationship_type,
            RelationshipDirection::Directed,
        )?;
        let existing_rel = db.get_relationship_by_canonical_key(&rel_key)?;
        let rel_id = existing_rel
            .as_ref()
            .map_or_else(new_id, |r| r.id.clone());

        db.upsert_relationship(&Relationship {
            id: rel_id.clone(),
            source_account_id: src_acc.id.clone(),
            target_account_id: dst_acc.id.clone(),
            relationship_type: edge.relationship_type.clone(),
            direction: RelationshipDirection::Directed,
            canonical_key: rel_key,
            first_seen_at: existing_rel
                .as_ref()
                .map_or_else(|| edge.observed_at.clone(), |r| r.first_seen_at.clone()),
            last_seen_at: Some(edge.observed_at.clone()),
            last_checked_at: Some(now_rfc3339.to_string()),
            created_at: existing_rel
                .as_ref()
                .map_or_else(|| now_rfc3339.to_string(), |r| r.created_at.clone()),
        })?;

        db.record_relationship_observation(&RelationshipObservation {
            id: new_id(),
            relationship_id: rel_id.clone(),
            run_id: None,
            source: parsed.report.adapter_id.clone(),
            authorization_scope: "official_export".to_string(),
            observation_state: ObservationState::ObservedPresent,
            scan_completeness: completeness,
            observed_at: edge.observed_at.clone(),
            created_at: now_rfc3339.to_string(),
        })?;

        let neighbor_id = if src_acc.id == root_account_id {
            dst_acc.id.clone()
        } else {
            src_acc.id.clone()
        };

        let next_depth = root_depth + 1;
        let prov_key = deterministic_provenance_key(
            &neighbor_id,
            side,
            Some(root_account_id),
            Some(&rel_id),
            next_depth,
            &parsed.report.adapter_id,
        );
        db.record_discovery_provenance(&DiscoveryProvenance {
            id: new_id(),
            investigation_id: investigation_id.to_string(),
            provenance_key: prov_key,
            account_id: neighbor_id.clone(),
            side,
            parent_account_id: Some(root_account_id.to_string()),
            relationship_id: Some(rel_id),
            layer_depth: next_depth,
            source: parsed.report.adapter_id.clone(),
            observed_at: edge.observed_at.clone(),
            created_at: now_rfc3339.to_string(),
        })?;

        let existing_side = db.get_account_side_state(investigation_id, &neighbor_id, side)?;
        if existing_side.is_none() {
            db.upsert_account_side_state(&AccountSideState {
                id: new_id(),
                investigation_id: investigation_id.to_string(),
                account_id: neighbor_id,
                side,
                min_depth: next_depth,
                expansion_status: ExpansionStatus::Discovered,
                analytical_score: 0,
                analytical_reasons: Vec::new(),
                last_error_code: None,
                discovered_at: now_rfc3339.to_string(),
                expanded_at: None,
                updated_at: now_rfc3339.to_string(),
            })?;
        }
        records_ingested += 1;
    }

    // Mark root side as expanded (or partial if export was partial)
    if let Some(mut rs) = root_side {
        rs.expansion_status = if parsed.report.is_partial {
            ExpansionStatus::PartiallyExpanded
        } else {
            ExpansionStatus::Expanded
        };
        rs.expanded_at = Some(now_rfc3339.to_string());
        rs.updated_at = now_rfc3339.to_string();
        db.upsert_account_side_state(&rs)?;
    }

    let clock = FixedClock::new(now_rfc3339);
    let engine = BidirectionalLayersEngine::new(db, &clock, freshness_window_seconds);
    let budget = db
        .get_investigation_budget(investigation_id)?
        .unwrap_or_else(|| InvestigationBudget::default_for(investigation_id, now_rfc3339));
    let (new_directed_paths, new_proximity_paths) =
        engine.recompute_paths_and_groups(investigation_id, &budget)?;

    let warnings = parsed
        .report
        .warnings
        .into_iter()
        .chain(parsed.report.errors)
        .map(|i| format!("{}: {}", i.file_name, i.message))
        .collect();

    Ok(OfficialExportIngestSummary {
        platform: norm_platform,
        records_ingested,
        warnings,
        new_directed_paths,
        new_proximity_paths,
    })
}
