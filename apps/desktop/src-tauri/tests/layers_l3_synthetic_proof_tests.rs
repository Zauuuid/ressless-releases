use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};

use desktop_lib::domain::discovery::{
    DiscoveredNeighbor, DiscoveryControl, DiscoverySource, FixedClock, NeighborPage,
    NeighborPageResult,
};
use desktop_lib::domain::entities::{
    Account, Investigation, InvestigationStatus, ObservationState, Relationship,
    RelationshipDirection, RelationshipObservation, ScanCompleteness,
};
use desktop_lib::domain::layers::{
    classify_observation_freshness, compute_path_hash, deterministic_provenance_key,
    AccountSideState, BidirectionalLayersEngine, ConnectionPath, DiscoveryProvenance,
    ExpansionStatus, FreshnessState, InvestigationBudget, InvestigationMode, InvestigationSide,
    LayersStopReason, PathKind, PathVerificationStatus,
};
use desktop_lib::domain::repositories::{
    AccountRepository, InvestigationRepository, ObservationRepository, RelationshipRepository,
};
use desktop_lib::domain::{canonical_account_key, canonical_relationship_key, new_id};
use desktop_lib::infrastructure::database::Database;

#[derive(Clone)]
enum MockFailure {
    NotAuthorized,
    Unavailable,
    TransientFailure,
}

struct MockSyntheticSource {
    id: String,
    neighbors: HashMap<String, Vec<DiscoveredNeighbor>>,
    completeness: HashMap<String, ScanCompleteness>,
    failures: HashMap<String, MockFailure>,
    calls: AtomicUsize,
    pause_after: Option<(usize, DiscoveryControl)>,
    cancel_after: Option<(usize, DiscoveryControl)>,
}

impl MockSyntheticSource {
    fn new(id: &str) -> Self {
        Self {
            id: id.to_string(),
            neighbors: HashMap::new(),
            completeness: HashMap::new(),
            failures: HashMap::new(),
            calls: AtomicUsize::new(0),
            pause_after: None,
            cancel_after: None,
        }
    }

    fn with_neighbors(mut self, handle: &str, list: Vec<DiscoveredNeighbor>) -> Self {
        self.neighbors.insert(handle.to_string(), list);
        self
    }

    fn with_completeness(mut self, handle: &str, comp: ScanCompleteness) -> Self {
        self.completeness.insert(handle.to_string(), comp);
        self
    }

    fn with_failure(mut self, handle: &str, failure: MockFailure) -> Self {
        self.failures.insert(handle.to_string(), failure);
        self
    }

    fn with_pause_after(mut self, n: usize, control: DiscoveryControl) -> Self {
        self.pause_after = Some((n, control));
        self
    }

    fn with_cancel_after(mut self, n: usize, control: DiscoveryControl) -> Self {
        self.cancel_after = Some((n, control));
        self
    }
}

impl DiscoverySource for MockSyntheticSource {
    fn source_id(&self) -> &str {
        &self.id
    }

    fn fetch_neighbors(
        &self,
        account: &Account,
        _requested_fields: &[String],
        _cursor: Option<&str>,
    ) -> NeighborPageResult {
        let count = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
        if let Some((limit, ctrl)) = &self.pause_after
            && count >= *limit
        {
            ctrl.pause();
        }
        if let Some((limit, ctrl)) = &self.cancel_after
            && count >= *limit
        {
            ctrl.cancel();
        }

        let key = account.primary_handle.as_deref().unwrap_or(&account.id);
        if let Some(fail) = self.failures.get(key) {
            return match fail {
                MockFailure::NotAuthorized => NeighborPageResult::NotAuthorized {
                    authorization_scope: "denied".to_string(),
                    reason: "not_authorized",
                },
                MockFailure::Unavailable => NeighborPageResult::Unavailable {
                    reason: "source_unavailable",
                },
                MockFailure::TransientFailure => NeighborPageResult::TransientFailure {
                    error_code: "timeout",
                },
            };
        }

        let list = self.neighbors.get(key).cloned().unwrap_or_default();
        let comp = self
            .completeness
            .get(key)
            .copied()
            .unwrap_or(ScanCompleteness::Complete);
        NeighborPageResult::Page(NeighborPage {
            neighbors: list,
            next_cursor: None,
            authorization_scope: "authorized".to_string(),
            completeness: comp,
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
    let c_key = canonical_account_key(platform, None, Some(handle)).expect("canonical key");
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

fn nb(handle: &str, rel_type: &str) -> DiscoveredNeighbor {
    DiscoveredNeighbor {
        platform: "instagram".to_string(),
        platform_account_id: None,
        primary_handle: Some(handle.to_string()),
        display_name: Some(handle.to_string()),
        relationship_type: rel_type.to_string(),
        direction: RelationshipDirection::Directed,
    }
}

fn default_budget(inv_id: &str, now: &str) -> InvestigationBudget {
    InvestigationBudget {
        investigation_id: inv_id.to_string(),
        max_target_depth: 4,
        max_investigator_depth: 4,
        max_accounts: 500,
        max_expansions: 50,
        max_requests: 200,
        desired_path_count: 5,
        stop_on_first_path: false,
        mode: InvestigationMode::Assisted,
        updated_at: now.to_string(),
    }
}

#[test]
fn s01_direct_connection() {
    let db = setup_db();
    let now = "2026-12-20T12:00:00Z";
    let clock = FixedClock::new(now);
    seed_investigation(&db, "s01", now);
    let t = seed_account(&db, "instagram", "target_s01", now);
    let i = seed_account(&db, "instagram", "inv_s01", now);

    let source = MockSyntheticSource::new("export")
        .with_neighbors("target_s01", vec![nb("inv_s01", "follows")]);

    let engine = BidirectionalLayersEngine::new(&db, &clock, 7 * 24 * 3600);
    engine
        .initialize_investigation("s01", &t.id, &i.id, &default_budget("s01", now))
        .unwrap();
    let out = engine
        .run_assisted_session("s01", &source, &DiscoveryControl::new())
        .unwrap();

    assert_eq!(out.directed_paths_found, 1);
    let paths = db.list_connection_paths("s01", Some(PathKind::Directed)).unwrap();
    assert_eq!(paths[0].hop_count, 1);
    assert_eq!(paths[0].verification_status, PathVerificationStatus::VerifiedCurrent);
}

#[test]
fn s02_single_intermediate_connection() {
    let db = setup_db();
    let now = "2026-12-20T12:00:00Z";
    let clock = FixedClock::new(now);
    seed_investigation(&db, "s02", now);
    let t = seed_account(&db, "instagram", "t_s02", now);
    let i = seed_account(&db, "instagram", "i_s02", now);

    let source = MockSyntheticSource::new("export")
        .with_neighbors("t_s02", vec![nb("a_s02", "follows")])
        .with_neighbors("a_s02", vec![nb("i_s02", "follows")]);

    let engine = BidirectionalLayersEngine::new(&db, &clock, 7 * 24 * 3600);
    engine
        .initialize_investigation("s02", &t.id, &i.id, &default_budget("s02", now))
        .unwrap();
    engine
        .run_assisted_session("s02", &source, &DiscoveryControl::new())
        .unwrap();

    let paths = db.list_connection_paths("s02", Some(PathKind::Directed)).unwrap();
    assert_eq!(paths.len(), 1);
    assert_eq!(paths[0].hop_count, 2);
}

#[test]
fn s03_multi_hop_intermediate_connection() {
    let db = setup_db();
    let now = "2026-12-20T12:00:00Z";
    let clock = FixedClock::new(now);
    seed_investigation(&db, "s03", now);
    let t = seed_account(&db, "instagram", "t_s03", now);
    let i = seed_account(&db, "instagram", "i_s03", now);

    let source = MockSyntheticSource::new("export")
        .with_neighbors("t_s03", vec![nb("a_s03", "follows")])
        .with_neighbors("a_s03", vec![nb("b_s03", "follows")])
        .with_neighbors("b_s03", vec![nb("c_s03", "follows")])
        .with_neighbors("c_s03", vec![nb("i_s03", "follows")]);

    let engine = BidirectionalLayersEngine::new(&db, &clock, 7 * 24 * 3600);
    engine
        .initialize_investigation("s03", &t.id, &i.id, &default_budget("s03", now))
        .unwrap();
    engine
        .run_assisted_session("s03", &source, &DiscoveryControl::new())
        .unwrap();

    let paths = db.list_connection_paths("s03", Some(PathKind::Directed)).unwrap();
    assert_eq!(paths.len(), 1);
    assert_eq!(paths[0].hop_count, 4);
}

#[test]
fn s04_no_connection_within_scope() {
    let db = setup_db();
    let now = "2026-12-20T12:00:00Z";
    let clock = FixedClock::new(now);
    seed_investigation(&db, "s04", now);
    let t = seed_account(&db, "instagram", "t_s04", now);
    let i = seed_account(&db, "instagram", "i_s04", now);

    let source = MockSyntheticSource::new("export")
        .with_neighbors("t_s04", vec![nb("t_friend", "follows")])
        .with_neighbors("i_s04", vec![nb("i_friend", "follows")]);

    let engine = BidirectionalLayersEngine::new(&db, &clock, 7 * 24 * 3600);
    engine
        .initialize_investigation("s04", &t.id, &i.id, &default_budget("s04", now))
        .unwrap();
    let out = engine
        .run_assisted_session("s04", &source, &DiscoveryControl::new())
        .unwrap();

    assert_eq!(out.directed_paths_found, 0);
    assert_eq!(out.proximity_paths_found, 0);
    assert_eq!(out.stop_reason, LayersStopReason::NoExpandableCandidates);
}

#[test]
fn s05_multiple_alternative_paths() {
    let db = setup_db();
    let now = "2026-12-20T12:00:00Z";
    let clock = FixedClock::new(now);
    seed_investigation(&db, "s05", now);
    let t = seed_account(&db, "instagram", "t_s05", now);
    let i = seed_account(&db, "instagram", "i_s05", now);

    let source = MockSyntheticSource::new("export")
        .with_neighbors(
            "t_s05",
            vec![
                nb("m1_s05", "follows"),
                nb("m2_s05", "follows"),
                nb("m3_s05", "follows"),
            ],
        )
        .with_neighbors("m1_s05", vec![nb("i_s05", "follows")])
        .with_neighbors("m2_s05", vec![nb("i_s05", "follows")])
        .with_neighbors("m3_s05", vec![nb("i_s05", "follows")]);

    let mut budget = default_budget("s05", now);
    budget.desired_path_count = 3;
    budget.stop_on_first_path = false;

    let engine = BidirectionalLayersEngine::new(&db, &clock, 7 * 24 * 3600);
    engine
        .initialize_investigation("s05", &t.id, &i.id, &budget)
        .unwrap();
    let out = engine
        .run_assisted_session("s05", &source, &DiscoveryControl::new())
        .unwrap();

    assert_eq!(out.directed_paths_found, 3);
    assert_eq!(out.stop_reason, LayersStopReason::DesiredPathsReached);
}

#[test]
fn s06_shared_accounts_both_sides() {
    let db = setup_db();
    let now = "2026-12-20T12:00:00Z";
    let clock = FixedClock::new(now);
    seed_investigation(&db, "s06", now);
    let t = seed_account(&db, "instagram", "t_s06", now);
    let i = seed_account(&db, "instagram", "i_s06", now);

    let source = MockSyntheticSource::new("export")
        .with_neighbors(
            "t_s06",
            vec![nb("alpha_only", "follows"), nb("shared_node", "follows")],
        )
        .with_neighbors("i_s06", vec![nb("shared_node", "follows")]);

    let engine = BidirectionalLayersEngine::new(&db, &clock, 7 * 24 * 3600);
    engine
        .initialize_investigation("s06", &t.id, &i.id, &default_budget("s06", now))
        .unwrap();
    let ctrl = DiscoveryControl::new();
    engine
        .expand_account("s06", &t.id, InvestigationSide::Target, &source, &ctrl)
        .unwrap();
    engine
        .expand_account("s06", &i.id, InvestigationSide::Investigator, &source, &ctrl)
        .unwrap();

    let cands = engine
        .recommend_next_candidates("s06", InvestigationSide::Target, 5)
        .unwrap();
    let shared_key = canonical_account_key("instagram", None, Some("shared_node")).unwrap();
    let shared_acc = db.get_account_by_canonical_key(&shared_key).unwrap().unwrap();
    assert_eq!(cands[0].account_id, shared_acc.id);
    assert!(cands[0]
        .reasons
        .iter()
        .any(|r| r == "present_on_opposite_side:+50"));
}

#[test]
fn s07_duplicate_accounts_multiple_provenance_branches() {
    let db = setup_db();
    let now = "2026-12-20T12:00:00Z";
    let clock = FixedClock::new(now);
    seed_investigation(&db, "s07", now);
    let t = seed_account(&db, "instagram", "t_s07", now);
    let i = seed_account(&db, "instagram", "i_s07", now);

    let source = MockSyntheticSource::new("export")
        .with_neighbors(
            "t_s07",
            vec![nb("p1_s07", "follows"), nb("p2_s07", "follows")],
        )
        .with_neighbors("p1_s07", vec![nb("dup_s07", "follows")])
        .with_neighbors("p2_s07", vec![nb("dup_s07", "follows")]);

    let engine = BidirectionalLayersEngine::new(&db, &clock, 7 * 24 * 3600);
    engine
        .initialize_investigation("s07", &t.id, &i.id, &default_budget("s07", now))
        .unwrap();
    let ctrl = DiscoveryControl::new();
    engine
        .expand_account("s07", &t.id, InvestigationSide::Target, &source, &ctrl)
        .unwrap();
    let p1_acc = db
        .get_account_by_canonical_key(&canonical_account_key("instagram", None, Some("p1_s07")).unwrap())
        .unwrap()
        .unwrap();
    let p2_acc = db
        .get_account_by_canonical_key(&canonical_account_key("instagram", None, Some("p2_s07")).unwrap())
        .unwrap()
        .unwrap();
    engine
        .expand_account("s07", &p1_acc.id, InvestigationSide::Target, &source, &ctrl)
        .unwrap();
    engine
        .expand_account("s07", &p2_acc.id, InvestigationSide::Target, &source, &ctrl)
        .unwrap();

    let dup_acc = db
        .get_account_by_canonical_key(&canonical_account_key("instagram", None, Some("dup_s07")).unwrap())
        .unwrap()
        .unwrap();
    let prov = db
        .list_discovery_provenance_for_account("s07", &dup_acc.id)
        .unwrap();
    assert_eq!(prov.len(), 2);

    let cands = engine
        .recommend_next_candidates("s07", InvestigationSide::Target, 5)
        .unwrap();
    let dup_cand = cands.iter().find(|c| c.account_id == dup_acc.id).unwrap();
    assert!(dup_cand.reasons.iter().any(|r| r == "multi_path:+12"));
}

#[test]
fn s08_incomplete_partial_data() {
    let db = setup_db();
    let now = "2026-12-20T12:00:00Z";
    let clock = FixedClock::new(now);
    seed_investigation(&db, "s08", now);
    let t = seed_account(&db, "instagram", "t_s08", now);
    let i = seed_account(&db, "instagram", "i_s08", now);

    let source = MockSyntheticSource::new("export")
        .with_neighbors("t_s08", vec![nb("i_s08", "follows")])
        .with_completeness("t_s08", ScanCompleteness::Partial);

    let engine = BidirectionalLayersEngine::new(&db, &clock, 7 * 24 * 3600);
    engine
        .initialize_investigation("s08", &t.id, &i.id, &default_budget("s08", now))
        .unwrap();
    engine
        .expand_account(
            "s08",
            &t.id,
            InvestigationSide::Target,
            &source,
            &DiscoveryControl::new(),
        )
        .unwrap();

    let paths = db.list_connection_paths("s08", Some(PathKind::Directed)).unwrap();
    assert_eq!(paths.len(), 1);
    assert_eq!(
        paths[0].verification_status,
        PathVerificationStatus::PartialEvidence
    );
}

#[test]
fn s09_historical_stale_vs_valid_prior_evidence() {
    let now = "2026-12-20T12:00:00Z";
    let window = 7 * 24 * 3600;

    let valid_prior = RelationshipObservation {
        id: "o1".to_string(),
        relationship_id: "r1".to_string(),
        run_id: Some("previous-investigation-42".to_string()),
        source: "official_export".to_string(),
        authorization_scope: "authorized".to_string(),
        observation_state: ObservationState::ObservedPresent,
        scan_completeness: ScanCompleteness::Complete,
        observed_at: "2026-12-18T12:00:00Z".to_string(),
        created_at: "2026-12-18T12:00:00Z".to_string(),
    };
    assert_eq!(
        classify_observation_freshness(&valid_prior, now, window),
        FreshnessState::Current
    );

    let stale_prior = RelationshipObservation {
        observed_at: "2026-11-01T12:00:00Z".to_string(),
        ..valid_prior
    };
    assert_eq!(
        classify_observation_freshness(&stale_prior, now, window),
        FreshnessState::Stale
    );
}

#[test]
fn s10_relationships_changed_between_snapshots() {
    let db = setup_db();
    let t1 = "2026-12-10T12:00:00Z";
    let t2 = "2026-12-20T12:00:00Z";
    seed_investigation(&db, "s10", t1);
    let t = seed_account(&db, "instagram", "t_s10", t1);
    let a = seed_account(&db, "instagram", "a_s10", t1);

    let rel_key =
        canonical_relationship_key(&t.id, &a.id, "follows", RelationshipDirection::Directed)
            .unwrap();
    let rel_id = new_id();
    db.upsert_relationship(&Relationship {
        id: rel_id.clone(),
        source_account_id: t.id.clone(),
        target_account_id: a.id.clone(),
        relationship_type: "follows".to_string(),
        direction: RelationshipDirection::Directed,
        canonical_key: rel_key,
        first_seen_at: t1.to_string(),
        last_seen_at: Some(t1.to_string()),
        last_checked_at: Some(t2.to_string()),
        created_at: t1.to_string(),
    })
    .unwrap();

    db.record_relationship_observation(&RelationshipObservation {
        id: new_id(),
        relationship_id: rel_id.clone(),
        run_id: None,
        source: "snapshot_1".to_string(),
        authorization_scope: "authorized".to_string(),
        observation_state: ObservationState::ObservedPresent,
        scan_completeness: ScanCompleteness::Complete,
        observed_at: t1.to_string(),
        created_at: t1.to_string(),
    })
    .unwrap();

    db.record_relationship_observation(&RelationshipObservation {
        id: new_id(),
        relationship_id: rel_id.clone(),
        run_id: None,
        source: "snapshot_2".to_string(),
        authorization_scope: "authorized".to_string(),
        observation_state: ObservationState::ObservedAbsentCompleteScan,
        scan_completeness: ScanCompleteness::Complete,
        observed_at: t2.to_string(),
        created_at: t2.to_string(),
    })
    .unwrap();

    let obs = db.list_relationship_observations(&rel_id).unwrap();
    assert_eq!(obs.len(), 2);
    assert_eq!(
        obs[0].observation_state,
        ObservationState::ObservedAbsentCompleteScan
    );
    assert_eq!(obs[1].observation_state, ObservationState::ObservedPresent);
}

#[test]
fn s11_large_branching_network_analytical_scorer_beats_plain_bfs() {
    let db = setup_db();
    let now = "2026-12-20T12:00:00Z";
    let clock = FixedClock::new(now);
    seed_investigation(&db, "s11", now);
    let t = seed_account(&db, "instagram", "t_s11", now);
    let i = seed_account(&db, "instagram", "i_s11", now);

    // Build 200+ node graph:
    // target -> decoy_00..decoy_49 (each decoy_k -> leaf_k_0..leaf_k_2) + z_bridge
    // investigator -> z_bridge (followed_by)
    let mut source = MockSyntheticSource::new("large_synthetic");
    let mut target_neighbors = Vec::new();
    for k in 0..50 {
        let decoy = format!("decoy_{k:02}");
        target_neighbors.push(nb(&decoy, "follows"));
        let leaves = (0..3)
            .map(|j| nb(&format!("leaf_{k:02}_{j}"), "follows"))
            .collect();
        source = source.with_neighbors(&decoy, leaves);
    }
    target_neighbors.push(nb("z_bridge", "follows"));
    source = source
        .with_neighbors("t_s11", target_neighbors)
        .with_neighbors("i_s11", vec![nb("z_bridge", "followed_by")]);

    let mut budget = default_budget("s11", now);
    budget.stop_on_first_path = true;
    budget.max_accounts = 500;
    budget.max_expansions = 100;

    let engine = BidirectionalLayersEngine::new(&db, &clock, 7 * 24 * 3600);
    engine
        .initialize_investigation("s11", &t.id, &i.id, &budget)
        .unwrap();
    let out = engine
        .run_assisted_session("s11", &source, &DiscoveryControl::new())
        .unwrap();
    assert_eq!(out.directed_paths_found, 1);

    // Plain single-side unweighted BFS from t_s11 in sorted neighbor order:
    let mut q: VecDeque<String> = VecDeque::new();
    let mut visited: HashSet<String> = HashSet::new();
    q.push_back("t_s11".to_string());
    visited.insert("t_s11".to_string());
    let mut plain_bfs_expansions = 0usize;
    let mut found_bfs = false;
    while let Some(curr) = q.pop_front() {
        plain_bfs_expansions += 1;
        if curr == "z_bridge" {
            found_bfs = true;
            break;
        }
        if let Some(nbs) = source.neighbors.get(&curr) {
            for entry in nbs {
                let h = entry.primary_handle.as_ref().unwrap().clone();
                if visited.insert(h.clone()) {
                    q.push_back(h);
                }
            }
        }
    }
    assert!(found_bfs);
    println!(
        "[S11 BENCHMARK] analytical_expansions={}, plain_bfs_expansions={}, total_nodes=203",
        out.expansions_performed, plain_bfs_expansions
    );
    assert!(
        (out.expansions_performed as usize) < plain_bfs_expansions,
        "analytical expansions ({}) must beat plain BFS ({})",
        out.expansions_performed,
        plain_bfs_expansions
    );
}

#[test]
fn s12_different_expansion_states_same_account_both_sides() {
    let db = setup_db();
    let now = "2026-12-20T12:00:00Z";
    seed_investigation(&db, "s12", now);
    let acc = seed_account(&db, "instagram", "dual_s12", now);

    db.upsert_account_side_state(&AccountSideState {
        id: new_id(),
        investigation_id: "s12".to_string(),
        account_id: acc.id.clone(),
        side: InvestigationSide::Target,
        min_depth: 1,
        expansion_status: ExpansionStatus::Expanded,
        analytical_score: 50,
        analytical_reasons: vec![],
        last_error_code: None,
        discovered_at: now.to_string(),
        expanded_at: Some(now.to_string()),
        updated_at: now.to_string(),
    })
    .unwrap();
    db.upsert_account_side_state(&AccountSideState {
        id: new_id(),
        investigation_id: "s12".to_string(),
        account_id: acc.id.clone(),
        side: InvestigationSide::Investigator,
        min_depth: 2,
        expansion_status: ExpansionStatus::Queued,
        analytical_score: 70,
        analytical_reasons: vec![],
        last_error_code: None,
        discovered_at: now.to_string(),
        expanded_at: None,
        updated_at: now.to_string(),
    })
    .unwrap();

    let t = db
        .get_account_side_state("s12", &acc.id, InvestigationSide::Target)
        .unwrap()
        .unwrap();
    let i = db
        .get_account_side_state("s12", &acc.id, InvestigationSide::Investigator)
        .unwrap()
        .unwrap();
    assert_eq!(t.expansion_status, ExpansionStatus::Expanded);
    assert_eq!(i.expansion_status, ExpansionStatus::Queued);
}

#[test]
fn s13_multiple_discovery_depths_single_account() {
    let db = setup_db();
    let now = "2026-12-20T12:00:00Z";
    seed_investigation(&db, "s13", now);
    let acc = seed_account(&db, "instagram", "multi_depth_s13", now);

    db.upsert_account_side_state(&AccountSideState {
        id: new_id(),
        investigation_id: "s13".to_string(),
        account_id: acc.id.clone(),
        side: InvestigationSide::Target,
        min_depth: 3,
        expansion_status: ExpansionStatus::Discovered,
        analytical_score: 10,
        analytical_reasons: vec![],
        last_error_code: None,
        discovered_at: now.to_string(),
        expanded_at: None,
        updated_at: now.to_string(),
    })
    .unwrap();

    // Later shorter path at depth 1 updates min_depth via ON CONFLICT MIN(...)
    db.upsert_account_side_state(&AccountSideState {
        id: new_id(),
        investigation_id: "s13".to_string(),
        account_id: acc.id.clone(),
        side: InvestigationSide::Target,
        min_depth: 1,
        expansion_status: ExpansionStatus::Discovered,
        analytical_score: 20,
        analytical_reasons: vec![],
        last_error_code: None,
        discovered_at: now.to_string(),
        expanded_at: None,
        updated_at: now.to_string(),
    })
    .unwrap();

    for (d, src) in [(3, "branch_a"), (1, "branch_b")] {
        let pk = deterministic_provenance_key(
            &acc.id,
            InvestigationSide::Target,
            None,
            None,
            d,
            src,
        );
        db.record_discovery_provenance(&DiscoveryProvenance {
            id: new_id(),
            investigation_id: "s13".to_string(),
            provenance_key: pk,
            account_id: acc.id.clone(),
            side: InvestigationSide::Target,
            parent_account_id: None,
            relationship_id: None,
            layer_depth: d,
            source: src.to_string(),
            observed_at: now.to_string(),
            created_at: now.to_string(),
        })
        .unwrap();
    }

    let state = db
        .get_account_side_state("s13", &acc.id, InvestigationSide::Target)
        .unwrap()
        .unwrap();
    assert_eq!(state.min_depth, 1);
    assert_eq!(
        db.list_discovery_provenance_for_account("s13", &acc.id)
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn s14_interrupted_paused_and_resumed_investigation() {
    let db = setup_db();
    let now = "2026-12-20T12:00:00Z";
    let clock = FixedClock::new(now);
    seed_investigation(&db, "s14", now);
    let t = seed_account(&db, "instagram", "t_s14", now);
    let i = seed_account(&db, "instagram", "i_s14", now);

    let ctrl = DiscoveryControl::new();
    let source = MockSyntheticSource::new("export")
        .with_neighbors("t_s14", vec![nb("mid_s14", "follows")])
        .with_neighbors("mid_s14", vec![nb("i_s14", "follows")])
        .with_pause_after(1, ctrl.clone());

    let engine = BidirectionalLayersEngine::new(&db, &clock, 7 * 24 * 3600);
    engine
        .initialize_investigation("s14", &t.id, &i.id, &default_budget("s14", now))
        .unwrap();

    let paused_out = engine
        .run_assisted_session("s14", &source, &ctrl)
        .unwrap();
    assert_eq!(paused_out.stop_reason, LayersStopReason::Paused);

    // Resume and finish with a fresh source without pause trigger
    ctrl.resume();
    let clean_source = MockSyntheticSource::new("export")
        .with_neighbors("t_s14", vec![nb("mid_s14", "follows")])
        .with_neighbors("mid_s14", vec![nb("i_s14", "follows")]);
    let resumed_out = engine
        .run_assisted_session("s14", &clean_source, &ctrl)
        .unwrap();
    assert_eq!(resumed_out.directed_paths_found, 1);
}

#[test]
fn s15_cancellation_during_active_session() {
    let db = setup_db();
    let now = "2026-12-20T12:00:00Z";
    let clock = FixedClock::new(now);
    seed_investigation(&db, "s15", now);
    let t = seed_account(&db, "instagram", "t_s15", now);
    let i = seed_account(&db, "instagram", "i_s15", now);

    let ctrl = DiscoveryControl::new();
    let source = MockSyntheticSource::new("export")
        .with_neighbors("t_s15", vec![nb("mid_s15", "follows")])
        .with_cancel_after(1, ctrl.clone());

    let engine = BidirectionalLayersEngine::new(&db, &clock, 7 * 24 * 3600);
    engine
        .initialize_investigation("s15", &t.id, &i.id, &default_budget("s15", now))
        .unwrap();
    let out = engine
        .run_assisted_session("s15", &source, &ctrl)
        .unwrap();

    assert_eq!(out.stop_reason, LayersStopReason::Cancelled);
    assert_eq!(db.count_distinct_investigation_accounts("s15").unwrap(), 3);
}

#[test]
fn s16_budget_exhaustion_with_queued_nodes() {
    let db = setup_db();
    let now = "2026-12-20T12:00:00Z";
    let clock = FixedClock::new(now);
    seed_investigation(&db, "s16", now);
    let t = seed_account(&db, "instagram", "t_s16", now);
    let i = seed_account(&db, "instagram", "i_s16", now);

    let source = MockSyntheticSource::new("export")
        .with_neighbors("t_s16", vec![nb("n1_s16", "follows")])
        .with_neighbors("n1_s16", vec![nb("n2_s16", "follows")])
        .with_neighbors("n2_s16", vec![nb("n3_s16", "follows")]);

    let mut budget = default_budget("s16", now);
    budget.max_expansions = 2;

    let engine = BidirectionalLayersEngine::new(&db, &clock, 7 * 24 * 3600);
    engine
        .initialize_investigation("s16", &t.id, &i.id, &budget)
        .unwrap();
    let out = engine
        .run_assisted_session("s16", &source, &DiscoveryControl::new())
        .unwrap();
    assert_eq!(out.stop_reason, LayersStopReason::BudgetExpansionsExhausted);

    // Also test max_accounts cap
    seed_investigation(&db, "s16b", now);
    let t2 = seed_account(&db, "instagram", "t_s16b", now);
    let i2 = seed_account(&db, "instagram", "i_s16b", now);
    let source2 = MockSyntheticSource::new("export").with_neighbors(
        "t_s16b",
        vec![
            nb("a_s16b", "follows"),
            nb("b_s16b", "follows"),
            nb("c_s16b", "follows"),
        ],
    );
    let mut b2 = default_budget("s16b", now);
    b2.max_accounts = 3;
    engine
        .initialize_investigation("s16b", &t2.id, &i2.id, &b2)
        .unwrap();
    let out2 = engine
        .run_assisted_session("s16b", &source2, &DiscoveryControl::new())
        .unwrap();
    assert_eq!(out2.stop_reason, LayersStopReason::BudgetAccountsExhausted);
}

#[test]
fn s17_partial_source_failure_preserves_healthy_branches() {
    let db = setup_db();
    let now = "2026-12-20T12:00:00Z";
    let clock = FixedClock::new(now);
    seed_investigation(&db, "s17", now);
    let t = seed_account(&db, "instagram", "t_s17", now);
    let i = seed_account(&db, "instagram", "i_s17", now);

    let source = MockSyntheticSource::new("export")
        .with_neighbors(
            "t_s17",
            vec![
                nb("bad_auth", "follows"),
                nb("bad_net", "follows"),
                nb("bad_unavail", "follows"),
                nb("good_bridge", "follows"),
            ],
        )
        .with_failure("bad_auth", MockFailure::NotAuthorized)
        .with_failure("bad_net", MockFailure::TransientFailure)
        .with_failure("bad_unavail", MockFailure::Unavailable)
        .with_neighbors("good_bridge", vec![nb("i_s17", "follows")]);

    let engine = BidirectionalLayersEngine::new(&db, &clock, 7 * 24 * 3600);
    engine
        .initialize_investigation("s17", &t.id, &i.id, &default_budget("s17", now))
        .unwrap();
    let out = engine
        .run_assisted_session("s17", &source, &DiscoveryControl::new())
        .unwrap();

    assert_eq!(out.directed_paths_found, 1);
    let auth_acc = db
        .get_account_by_canonical_key(&canonical_account_key("instagram", None, Some("bad_auth")).unwrap())
        .unwrap()
        .unwrap();
    let net_acc = db
        .get_account_by_canonical_key(&canonical_account_key("instagram", None, Some("bad_net")).unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(
        db.get_account_side_state("s17", &auth_acc.id, InvestigationSide::Target)
            .unwrap()
            .unwrap()
            .expansion_status,
        ExpansionStatus::Restricted
    );
    assert_eq!(
        db.get_account_side_state("s17", &net_acc.id, InvestigationSide::Target)
            .unwrap()
            .unwrap()
            .expansion_status,
        ExpansionStatus::Failed
    );
}

#[test]
fn s18_directed_relationship_validation_vs_proximity() {
    let db = setup_db();
    let now = "2026-12-20T12:00:00Z";
    let clock = FixedClock::new(now);
    seed_investigation(&db, "s18", now);
    let t = seed_account(&db, "instagram", "t_s18", now);
    let i = seed_account(&db, "instagram", "i_s18", now);

    // T -> A, B -> A (via A followed_by B), B -> I
    let source = MockSyntheticSource::new("export")
        .with_neighbors("t_s18", vec![nb("a_s18", "follows")])
        .with_neighbors("a_s18", vec![nb("b_s18", "followed_by")])
        .with_neighbors("b_s18", vec![nb("i_s18", "follows")]);

    let engine = BidirectionalLayersEngine::new(&db, &clock, 7 * 24 * 3600);
    engine
        .initialize_investigation("s18", &t.id, &i.id, &default_budget("s18", now))
        .unwrap();
    engine
        .run_assisted_session("s18", &source, &DiscoveryControl::new())
        .unwrap();

    assert!(db
        .list_connection_paths("s18", Some(PathKind::Directed))
        .unwrap()
        .is_empty());
    let prox = db
        .list_connection_paths("s18", Some(PathKind::UndirectedProximity))
        .unwrap();
    assert_eq!(prox.len(), 1);
    let dirs: Vec<&str> = prox[0].edges.iter().map(|e| e.traversal_dir.as_str()).collect();
    assert_eq!(dirs, vec!["forward", "reverse", "forward"]);
}

#[test]
fn s19_historical_evidence_update_upgrades_path_verification() {
    let db = setup_db();
    let stale_time = "2026-11-01T12:00:00Z";
    let now = "2026-12-20T12:00:00Z";
    let clock = FixedClock::new(stale_time);
    seed_investigation(&db, "s19", stale_time);
    let t = seed_account(&db, "instagram", "t_s19", stale_time);
    let i = seed_account(&db, "instagram", "i_s19", stale_time);

    let source = MockSyntheticSource::new("export")
        .with_neighbors("t_s19", vec![nb("i_s19", "follows")]);
    let engine = BidirectionalLayersEngine::new(&db, &clock, 7 * 24 * 3600);
    let budget = default_budget("s19", stale_time);
    engine
        .initialize_investigation("s19", &t.id, &i.id, &budget)
        .unwrap();
    engine
        .expand_account(
            "s19",
            &t.id,
            InvestigationSide::Target,
            &source,
            &DiscoveryControl::new(),
        )
        .unwrap();

    // Advance clock to `now` -> existing observation is stale.
    clock.set(now);
    engine.recompute_paths_and_groups("s19", &budget).unwrap();
    let stale_paths = db.list_connection_paths("s19", Some(PathKind::Directed)).unwrap();
    assert_eq!(
        stale_paths[0].verification_status,
        PathVerificationStatus::StaleEvidence
    );

    // Record a fresh Current observation on the relationship and recompute.
    let rel_id = stale_paths[0].edges[0].relationship_id.clone();
    db.record_relationship_observation(&RelationshipObservation {
        id: new_id(),
        relationship_id: rel_id,
        run_id: None,
        source: "fresh_recheck".to_string(),
        authorization_scope: "authorized".to_string(),
        observation_state: ObservationState::ObservedPresent,
        scan_completeness: ScanCompleteness::Complete,
        observed_at: now.to_string(),
        created_at: now.to_string(),
    })
    .unwrap();
    engine.recompute_paths_and_groups("s19", &budget).unwrap();

    let fresh_paths = db.list_connection_paths("s19", Some(PathKind::Directed)).unwrap();
    assert_eq!(
        fresh_paths[0].verification_status,
        PathVerificationStatus::VerifiedCurrent
    );
}

#[test]
fn s20_multiple_paths_sharing_intermediate_nodes() {
    let db = setup_db();
    let now = "2026-12-20T12:00:00Z";
    seed_investigation(&db, "s20", now);

    for (pid, nodes) in [
        ("p_txi", vec!["T", "X", "I"]),
        ("p_txzi", vec!["T", "X", "Z", "I"]),
        ("p_tyi", vec!["T", "Y", "I"]),
    ] {
        let owned: Vec<String> = nodes.into_iter().map(String::from).collect();
        db.upsert_connection_path(&ConnectionPath {
            id: pid.to_string(),
            investigation_id: "s20".to_string(),
            path_kind: PathKind::Directed,
            path_hash: compute_path_hash(PathKind::Directed, &owned, &[]),
            hop_count: (owned.len() - 1) as i64,
            nodes: owned,
            edges: Vec::new(),
            verification_status: PathVerificationStatus::VerifiedCurrent,
            discovered_at: now.to_string(),
        })
        .unwrap();
    }

    let paths = db.list_connection_paths("s20", Some(PathKind::Directed)).unwrap();
    let groups = desktop_lib::domain::layers::compute_independent_path_groups(&paths, 5);
    for (_, member_ids) in &groups {
        assert!(
            !(member_ids.contains(&"p_txi".to_string())
                && member_ids.contains(&"p_txzi".to_string())),
            "paths sharing intermediate node X must not be in the same independent group"
        );
    }
}

#[test]
fn s21_independent_path_groups_persisted_and_ranked() {
    let db = setup_db();
    let now = "2026-12-20T12:00:00Z";
    seed_investigation(&db, "s21", now);

    for (pid, nodes) in [
        ("ind_1", vec!["T", "A", "I"]),
        ("ind_2", vec!["T", "B", "I"]),
        ("ind_3", vec!["T", "C", "I"]),
        ("overlap_a", vec!["T", "A", "D", "I"]),
    ] {
        let owned: Vec<String> = nodes.into_iter().map(String::from).collect();
        db.upsert_connection_path(&ConnectionPath {
            id: pid.to_string(),
            investigation_id: "s21".to_string(),
            path_kind: PathKind::Directed,
            path_hash: compute_path_hash(PathKind::Directed, &owned, &[]),
            hop_count: (owned.len() - 1) as i64,
            nodes: owned,
            edges: Vec::new(),
            verification_status: PathVerificationStatus::VerifiedCurrent,
            discovered_at: now.to_string(),
        })
        .unwrap();
    }

    let paths = db.list_connection_paths("s21", Some(PathKind::Directed)).unwrap();
    let groups = desktop_lib::domain::layers::compute_independent_path_groups(&paths, 5);
    db.replace_independent_path_groups("s21", PathKind::Directed, &groups, now)
        .unwrap();

    let persisted = db
        .list_independent_path_groups("s21", Some(PathKind::Directed))
        .unwrap();
    assert!(!persisted.is_empty());
    assert_eq!(persisted[0].group_rank, 1);
    assert_eq!(persisted[0].path_count, 3);
    assert_eq!(
        persisted[0].path_ids,
        vec![
            "ind_1".to_string(),
            "ind_2".to_string(),
            "ind_3".to_string()
        ]
    );
}

#[test]
fn rerun_does_not_search_the_same_accounts_again_and_merges_identity() {
    let db = setup_db();
    let now = "2026-12-20T12:00:00Z";
    let clock = FixedClock::new(now);
    seed_investigation(&db, "rerun", now);
    let t = seed_account(&db, "instagram", "target_r", now);
    let i = seed_account(&db, "instagram", "me_r", now);
    // The provider returns the investigator with a platform id; we typed only the handle.
    let mut me_with_id = nb("Me_R", "follows");
    me_with_id.platform_account_id = Some("42".to_string());
    let source = MockSyntheticSource::new("mock").with_neighbors("target_r", vec![me_with_id]);
    let engine = BidirectionalLayersEngine::new(&db, &clock, 3600);
    let mut budget = default_budget("rerun", now);
    budget.max_target_depth = 1;
    budget.max_investigator_depth = 1;

    engine
        .initialize_investigation("rerun", &t.id, &i.id, &budget)
        .unwrap();
    let first = engine
        .run_assisted_session("rerun", &source, &DiscoveryControl::new())
        .unwrap();
    assert_eq!(first.expansions_performed, 2);
    assert_eq!(first.directed_paths_found, 1, "one person must be one node");

    engine
        .initialize_investigation("rerun", &t.id, &i.id, &budget)
        .unwrap();
    let second = engine
        .run_assisted_session("rerun", &source, &DiscoveryControl::new())
        .unwrap();
    assert_eq!(second.expansions_performed, 0);
    assert_eq!(source.calls.load(Ordering::SeqCst), 2);
}

#[test]
fn rate_limit_stops_the_run_and_keeps_the_account_retryable() {
    struct Limited(AtomicUsize);
    impl DiscoverySource for Limited {
        fn source_id(&self) -> &str {
            "limited"
        }
        fn fetch_neighbors(&self, _: &Account, _: &[String], _: Option<&str>) -> NeighborPageResult {
            self.0.fetch_add(1, Ordering::SeqCst);
            NeighborPageResult::TransientFailure {
                error_code: "rate_limited",
            }
        }
    }
    let db = setup_db();
    let now = "2026-12-20T12:00:00Z";
    let clock = FixedClock::new(now);
    seed_investigation(&db, "limit", now);
    let t = seed_account(&db, "instagram", "target_l", now);
    let i = seed_account(&db, "instagram", "me_l", now);
    let engine = BidirectionalLayersEngine::new(&db, &clock, 3600);
    engine
        .initialize_investigation("limit", &t.id, &i.id, &default_budget("limit", now))
        .unwrap();
    let source = Limited(AtomicUsize::new(0));
    for calls in 1..=2 {
        let out = engine
            .run_assisted_session("limit", &source, &DiscoveryControl::new())
            .unwrap();
        assert_eq!(out.stop_reason, LayersStopReason::RateLimited);
        assert_eq!(source.0.load(Ordering::SeqCst), calls);
    }
}
