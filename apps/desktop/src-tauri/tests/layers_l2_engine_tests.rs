use std::collections::HashMap;

use desktop_lib::domain::discovery::{
    DiscoveredNeighbor, DiscoveryControl, DiscoverySource, FixedClock, NeighborPage,
    NeighborPageResult,
};
use desktop_lib::domain::entities::{
    Account, Investigation, InvestigationStatus, ObservationState, RelationshipDirection,
    RelationshipObservation, ScanCompleteness,
};
use desktop_lib::domain::layers::{
    classify_observation_freshness, compose_path_verification, compute_independent_path_groups,
    compute_path_hash, find_directed_paths, find_proximity_paths, score_candidate,
    sort_candidates, AccountAnnotation, AccountIntelligenceService, AccountSideState,
    BidirectionalLayersEngine, ConnectionPath, ExpansionStatus, FreshnessState, GraphEdge,
    InvestigationBudget, InvestigationMode, InvestigationSide, PathKind, PathVerificationStatus,
    ScoringInput,
};
use desktop_lib::domain::repositories::{AccountRepository, InvestigationRepository};
use desktop_lib::domain::{canonical_account_key, new_id};
use desktop_lib::infrastructure::database::Database;

struct MockDiscoverySource {
    name: String,
    pages: HashMap<String, Vec<DiscoveredNeighbor>>,
}

impl MockDiscoverySource {
    fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            pages: HashMap::new(),
        }
    }

    fn with_neighbors(mut self, handle: &str, neighbors: Vec<DiscoveredNeighbor>) -> Self {
        self.pages.insert(handle.to_string(), neighbors);
        self
    }
}

impl DiscoverySource for MockDiscoverySource {
    fn source_id(&self) -> &str {
        &self.name
    }

    fn fetch_neighbors(
        &self,
        account: &Account,
        _requested_fields: &[String],
        _cursor: Option<&str>,
    ) -> NeighborPageResult {
        let key = account.primary_handle.as_deref().unwrap_or(&account.id);
        let neighbors = self.pages.get(key).cloned().unwrap_or_default();
        NeighborPageResult::Page(NeighborPage {
            neighbors,
            next_cursor: None,
            authorization_scope: "authorized".to_string(),
            completeness: ScanCompleteness::Complete,
        })
    }
}

fn setup_db() -> Database {
    Database::open_in_memory().expect("open in-memory db")
}

fn seed_investigation(db: &Database, id: &str, now: &str) {
    db.create_investigation(&Investigation {
        id: id.to_string(),
        title: format!("Investigation {id}"),
        description: None,
        status: InvestigationStatus::Active,
        retention_days: None,
        created_at: now.to_string(),
        updated_at: now.to_string(),
    })
    .expect("create investigation");
}

fn seed_account(db: &Database, platform: &str, handle: &str, now: &str) -> Account {
    let c_key = canonical_account_key(platform, None, Some(handle)).expect("canonical_account_key");
    db.upsert_account(&Account {
        id: new_id(),
        platform: platform.to_string(),
        platform_account_id: None,
        canonical_key: c_key,
        primary_handle: Some(handle.to_string()),
        display_name: Some(handle.to_string()),
        created_at: now.to_string(),
        updated_at: now.to_string(),
    })
    .expect("upsert account")
}

fn make_neighbor(platform: &str, handle: &str, rel_type: &str) -> DiscoveredNeighbor {
    DiscoveredNeighbor {
        platform: platform.to_string(),
        platform_account_id: None,
        primary_handle: Some(handle.to_string()),
        display_name: Some(handle.to_string()),
        relationship_type: rel_type.to_string(),
        direction: RelationshipDirection::Directed,
    }
}

#[test]
fn l2_dual_side_independent_expansion_states() {
    let db = setup_db();
    let now = "2026-12-20T12:00:00Z";
    seed_investigation(&db, "inv-dual", now);
    let bridge = seed_account(&db, "instagram", "bridge_user", now);

    db.upsert_account_side_state(&AccountSideState {
        id: new_id(),
        investigation_id: "inv-dual".to_string(),
        account_id: bridge.id.clone(),
        side: InvestigationSide::Target,
        min_depth: 1,
        expansion_status: ExpansionStatus::Expanded,
        analytical_score: 40,
        analytical_reasons: vec!["target_expanded".to_string()],
        last_error_code: None,
        discovered_at: now.to_string(),
        expanded_at: Some(now.to_string()),
        updated_at: now.to_string(),
    })
    .expect("upsert target side");

    db.upsert_account_side_state(&AccountSideState {
        id: new_id(),
        investigation_id: "inv-dual".to_string(),
        account_id: bridge.id.clone(),
        side: InvestigationSide::Investigator,
        min_depth: 2,
        expansion_status: ExpansionStatus::Queued,
        analytical_score: 75,
        analytical_reasons: vec!["present_on_opposite_side:+50".to_string()],
        last_error_code: None,
        discovered_at: now.to_string(),
        expanded_at: None,
        updated_at: now.to_string(),
    })
    .expect("upsert investigator side");

    let t_state = db
        .get_account_side_state("inv-dual", &bridge.id, InvestigationSide::Target)
        .expect("get target side")
        .expect("target state exists");
    let i_state = db
        .get_account_side_state("inv-dual", &bridge.id, InvestigationSide::Investigator)
        .expect("get investigator side")
        .expect("investigator state exists");

    assert_eq!(t_state.expansion_status, ExpansionStatus::Expanded);
    assert_eq!(t_state.min_depth, 1);
    assert_eq!(i_state.expansion_status, ExpansionStatus::Queued);
    assert_eq!(i_state.min_depth, 2);
}

#[test]
fn l2_evidence_level_freshness_reuses_valid_prior_investigation_evidence() {
    let now = "2026-12-20T12:00:00Z";
    let window = 7 * 24 * 3600;

    let prior_valid = RelationshipObservation {
        id: "obs-1".to_string(),
        relationship_id: "rel-1".to_string(),
        run_id: Some("prior-investigation-run-99".to_string()),
        source: "official_export".to_string(),
        authorization_scope: "authorized".to_string(),
        observation_state: ObservationState::ObservedPresent,
        scan_completeness: ScanCompleteness::Complete,
        observed_at: "2026-12-19T12:00:00Z".to_string(),
        created_at: "2026-12-19T12:00:00Z".to_string(),
    };
    assert_eq!(
        classify_observation_freshness(&prior_valid, now, window),
        FreshnessState::Current
    );

    let stale_obs = RelationshipObservation {
        observed_at: "2026-12-01T12:00:00Z".to_string(),
        ..prior_valid.clone()
    };
    assert_eq!(
        classify_observation_freshness(&stale_obs, now, window),
        FreshnessState::Stale
    );

    let partial_obs = RelationshipObservation {
        scan_completeness: ScanCompleteness::Partial,
        ..prior_valid.clone()
    };
    assert_eq!(
        classify_observation_freshness(&partial_obs, now, window),
        FreshnessState::Incomplete
    );

    let unavailable_obs = RelationshipObservation {
        observation_state: ObservationState::Unavailable,
        ..prior_valid
    };
    assert_eq!(
        classify_observation_freshness(&unavailable_obs, now, window),
        FreshnessState::Unavailable
    );

    assert_eq!(
        compose_path_verification(&[FreshnessState::Current, FreshnessState::Current]),
        PathVerificationStatus::VerifiedCurrent
    );
    assert_eq!(
        compose_path_verification(&[FreshnessState::Current, FreshnessState::Stale]),
        PathVerificationStatus::StaleEvidence
    );
    assert_eq!(
        compose_path_verification(&[FreshnessState::Current, FreshnessState::Incomplete]),
        PathVerificationStatus::PartialEvidence
    );
}

#[test]
fn l2_directed_vs_undirected_proximity_never_conflated() {
    let edges = vec![GraphEdge {
        relationship_id: "r1".to_string(),
        source_account_id: "B".to_string(),
        target_account_id: "A".to_string(),
        relationship_type: "follows".to_string(),
        direction: RelationshipDirection::Directed,
        freshness: FreshnessState::Current,
        observed_at: "2026-12-20T12:00:00Z".to_string(),
        source: "export".to_string(),
    }];

    let directed = find_directed_paths(&edges, "A", "B", 3, 4);
    assert!(directed.is_empty(), "B->A must never imply A->B");

    let proximity = find_proximity_paths(&edges, "A", "B", 3, 4);
    assert_eq!(proximity.len(), 1);
    assert_eq!(proximity[0].nodes, vec!["A", "B"]);
    assert_eq!(proximity[0].edges[0].traversal_dir, "reverse");
}

#[test]
fn l2_analytical_score_separated_from_user_priority() {
    let bridge = score_candidate(
        &ScoringInput {
            account_id: "acc_bridge".to_string(),
            side: InvestigationSide::Target,
            min_depth: 1,
            expansion_status: ExpansionStatus::Discovered,
            present_on_opposite_side: true,
            provenance_count: 2,
            local_link_count: 2,
            has_mutual_relationship: true,
            has_incomplete_or_stale_evidence: false,
        },
        0,
    );

    let manual_fav = score_candidate(
        &ScoringInput {
            account_id: "acc_manual_fav".to_string(),
            side: InvestigationSide::Target,
            min_depth: 2,
            expansion_status: ExpansionStatus::Discovered,
            present_on_opposite_side: false,
            provenance_count: 1,
            local_link_count: 1,
            has_mutual_relationship: false,
            has_incomplete_or_stale_evidence: false,
        },
        1,
    );

    assert!(bridge.analytical_score > manual_fav.analytical_score);
    assert_eq!(manual_fav.user_priority, 1);

    let mut list = vec![manual_fav, bridge];
    sort_candidates(&mut list, false);
    assert_eq!(list[0].account_id, "acc_bridge");

    sort_candidates(&mut list, true);
    assert_eq!(list[0].account_id, "acc_manual_fav");
}

#[test]
fn l2_independent_path_groups_detect_vertex_disjoint_sets() {
    let make_path = |id: &str, nodes: Vec<&str>| ConnectionPath {
        id: id.to_string(),
        investigation_id: "inv-1".to_string(),
        path_kind: PathKind::Directed,
        path_hash: compute_path_hash(
            PathKind::Directed,
            &nodes.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
            &[],
        ),
        hop_count: (nodes.len() - 1) as i64,
        nodes: nodes.into_iter().map(|s| s.to_string()).collect(),
        edges: Vec::new(),
        verification_status: PathVerificationStatus::VerifiedCurrent,
        discovered_at: "2026-12-20T12:00:00Z".to_string(),
    };

    let p1 = make_path("p1", vec!["T", "X", "I"]);
    let p2 = make_path("p2", vec!["T", "Y", "I"]);
    let p3 = make_path("p3", vec!["T", "X", "Z", "I"]);

    let groups = compute_independent_path_groups(&[p1, p2, p3], 5);
    assert!(!groups.is_empty());
    assert_eq!(groups[0].0, 1);
    assert_eq!(groups[0].1, vec!["p1".to_string(), "p2".to_string()]);
}

#[test]
fn l2_bidirectional_engine_unbalanced_expansion_and_account_dossier() {
    let db = setup_db();
    let now = "2026-12-20T12:00:00Z";
    let clock = FixedClock::new(now);
    seed_investigation(&db, "inv-unbalanced", now);

    let target = seed_account(&db, "instagram", "target_user", now);
    let investigator = seed_account(&db, "instagram", "investigator_user", now);

    let source = MockDiscoverySource::new("synthetic_export")
        .with_neighbors(
            "target_user",
            vec![make_neighbor("instagram", "a1", "follows")],
        )
        .with_neighbors("a1", vec![make_neighbor("instagram", "a2", "follows")])
        .with_neighbors(
            "a2",
            vec![make_neighbor("instagram", "bridge", "follows")],
        )
        .with_neighbors(
            "investigator_user",
            vec![make_neighbor("instagram", "bridge", "followed_by")],
        );

    let budget = InvestigationBudget {
        investigation_id: "inv-unbalanced".to_string(),
        max_target_depth: 3,
        max_investigator_depth: 1,
        max_accounts: 100,
        max_expansions: 20,
        max_requests: 50,
        desired_path_count: 2,
        stop_on_first_path: false,
        mode: InvestigationMode::Assisted,
        updated_at: now.to_string(),
    };

    let engine = BidirectionalLayersEngine::new(&db, &clock, 7 * 24 * 3600);
    engine
        .initialize_investigation("inv-unbalanced", &target.id, &investigator.id, &budget)
        .expect("init investigation");

    let control = DiscoveryControl::new();
    let outcome = engine
        .run_assisted_session("inv-unbalanced", &source, &control)
        .expect("run assisted session");

    assert!(outcome.directed_paths_found >= 1);

    let directed_paths = db
        .list_connection_paths("inv-unbalanced", Some(PathKind::Directed))
        .expect("list directed paths");
    assert_eq!(directed_paths.len(), 1);
    assert_eq!(directed_paths[0].hop_count, 4);

    let bridge_key =
        canonical_account_key("instagram", None, Some("bridge")).expect("bridge canonical key");
    let bridge_acc = db
        .get_account_by_canonical_key(&bridge_key)
        .expect("get bridge")
        .expect("bridge exists");

    db.upsert_account_annotation(&AccountAnnotation {
        id: new_id(),
        investigation_id: "inv-unbalanced".to_string(),
        account_id: bridge_acc.id.clone(),
        note: Some("Key intermediary".to_string()),
        tags: vec!["intermediary".to_string()],
        user_priority: 1,
        is_excluded: false,
        updated_at: now.to_string(),
    })
    .expect("save annotation");

    let dossier = AccountIntelligenceService::build_account_dossier(
        &db,
        "inv-unbalanced",
        &bridge_acc.id,
        7 * 24 * 3600,
        now,
    )
    .expect("build dossier");

    assert_eq!(
        dossier.target_side_state.as_ref().map(|s| s.min_depth),
        Some(3)
    );
    assert_eq!(
        dossier.investigator_side_state.as_ref().map(|s| s.min_depth),
        Some(1)
    );
    assert_eq!(dossier.connecting_paths.len(), 2);
    assert_eq!(
        dossier.annotation.as_ref().and_then(|a| a.note.as_deref()),
        Some("Key intermediary")
    );
    assert_eq!(
        dossier.appearances_in_investigations,
        vec!["inv-unbalanced".to_string()]
    );
}
