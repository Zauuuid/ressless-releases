use crate::domain::error::DomainError;
use crate::domain::layers::{
    classify_observation_freshness, AccountIntelligenceDossier, FreshnessState,
    InvestigationSide, RelationshipWithFreshness,
};
use crate::domain::repositories::{AccountRepository, ObservationRepository};
use crate::infrastructure::database::Database;

pub struct AccountIntelligenceService;

impl AccountIntelligenceService {
    /// Builds a complete intelligence dossier for `account_id` within `investigation_id`,
    /// preserving independent side states, discovery provenance, evidence freshness,
    /// cross-investigation appearances, annotations, and connecting paths.
    pub fn build_account_dossier(
        db: &Database,
        investigation_id: &str,
        account_id: &str,
        freshness_window_seconds: i64,
        now_rfc3339: &str,
    ) -> Result<AccountIntelligenceDossier, DomainError> {
        let account = db
            .get_account(account_id)?
            .ok_or(DomainError::NotFound)?;

        let target_side_state =
            db.get_account_side_state(investigation_id, account_id, InvestigationSide::Target)?;
        let investigator_side_state = db.get_account_side_state(
            investigation_id,
            account_id,
            InvestigationSide::Investigator,
        )?;

        let provenance_records =
            db.list_discovery_provenance_for_account(investigation_id, account_id)?;

        let raw_rels = db.list_relationships_involving_accounts(&[account_id.to_string()])?;
        let mut relationships = Vec::with_capacity(raw_rels.len());
        for rel in raw_rels {
            let obs_list = db.list_relationship_observations(&rel.id)?;
            let latest_observation = obs_list
                .iter()
                .max_by(|a, b| a.observed_at.cmp(&b.observed_at))
                .cloned();
            let freshness = latest_observation.as_ref().map_or(
                FreshnessState::Incomplete,
                |o| classify_observation_freshness(o, now_rfc3339, freshness_window_seconds),
            );
            relationships.push(RelationshipWithFreshness {
                relationship: rel,
                latest_observation,
                freshness,
            });
        }

        let appearances_in_investigations = db.list_investigations_for_account(account_id)?;
        let annotation = db.get_account_annotation(investigation_id, account_id)?;

        let all_paths = db.list_connection_paths(investigation_id, None)?;
        let connecting_paths = all_paths
            .into_iter()
            .filter(|p| p.nodes.iter().any(|n| n == account_id))
            .collect();

        Ok(AccountIntelligenceDossier {
            account,
            target_side_state,
            investigator_side_state,
            provenance_records,
            relationships,
            appearances_in_investigations,
            annotation,
            connecting_paths,
        })
    }
}
