use std::collections::HashMap;
use std::time::Instant;

use desktop_lib::domain::*;
use desktop_lib::infrastructure::database::Database;
use tempfile::TempDir;

struct SyntheticBenchSource {
    adj: HashMap<String, Vec<DiscoveredNeighbor>>,
}

impl SyntheticBenchSource {
    fn build(num_accounts: usize, edges_per_node: usize, seed: u64) -> Self {
        let mut state = seed;
        let mut next_u64 = || -> u64 {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            state
        };

        let mut adj: HashMap<String, Vec<DiscoveredNeighbor>> = HashMap::with_capacity(num_accounts);
        for i in 0..num_accounts {
            let mut neighbors = Vec::with_capacity(edges_per_node);
            // Guarantee connectivity along a spanning backbone + deterministic pseudo-random cross-edges
            let next_backbone = (i + 1) % num_accounts;
            neighbors.push(DiscoveredNeighbor {
                platform: "bench".to_string(),
                platform_account_id: Some(format!("acc-{next_backbone}")),
                primary_handle: Some(format!("user_{next_backbone}")),
                display_name: None,
                relationship_type: "follows".to_string(),
                direction: RelationshipDirection::Directed,
            });
            for _ in 1..edges_per_node {
                let target = (next_u64() as usize) % num_accounts;
                neighbors.push(DiscoveredNeighbor {
                    platform: "bench".to_string(),
                    platform_account_id: Some(format!("acc-{target}")),
                    primary_handle: Some(format!("user_{target}")),
                    display_name: None,
                    relationship_type: "follows".to_string(),
                    direction: RelationshipDirection::Directed,
                });
            }
            adj.insert(format!("bench:id:acc-{i}"), neighbors);
        }
        Self { adj }
    }
}

impl DiscoverySource for SyntheticBenchSource {
    fn source_id(&self) -> &str {
        "synthetic_bench"
    }

    fn fetch_neighbors(
        &self,
        account: &Account,
        _requested_fields: &[String],
        _cursor: Option<&str>,
    ) -> NeighborPageResult {
        let neighbors = self
            .adj
            .get(&account.canonical_key)
            .cloned()
            .unwrap_or_default();
        NeighborPageResult::Page(NeighborPage {
            neighbors,
            next_cursor: None,
            authorization_scope: "bench".to_string(),
            completeness: ScanCompleteness::Complete,
        })
    }
}

fn run_once(db: &Database, source: &SyntheticBenchSource, max_accounts: i64, max_edges: i64) -> (u128, usize, usize) {
    let clock = FixedClock::new("2026-12-20T12:00:00Z");
    let now = "2026-12-20T12:00:00Z".to_string();
    let inv_id = new_id();
    db.create_investigation(&Investigation {
        id: inv_id.clone(),
        title: "Bench".to_string(),
        description: None,
        status: InvestigationStatus::Active,
        retention_days: None,
        created_at: now.clone(),
        updated_at: now.clone(),
    })
    .unwrap();

    let root = db
        .upsert_account(&Account {
            id: new_id(),
            platform: "bench".to_string(),
            platform_account_id: Some("acc-0".to_string()),
            canonical_key: "bench:id:acc-0".to_string(),
            primary_handle: Some("user_0".to_string()),
            display_name: None,
            created_at: now.clone(),
            updated_at: now,
        })
        .unwrap();

    let engine = DiscoveryEngine::new(db, &clock);
    let t0 = Instant::now();
    let summary = engine
        .start_run(
            &DiscoveryConfig {
                investigation_id: inv_id,
                root_account_id: root.id,
                mode: ExplorationMode::FullRecheck,
                requested_fields: vec![],
                budgets: DiscoveryBudgets {
                    max_depth: 10,
                    max_accounts,
                    max_edges,
                    max_requests: max_accounts + 10,
                    max_elapsed_ms: None,
                    max_attempts_per_job: 1,
                },
                freshness_max_age_seconds: 3600,
            },
            source,
            &DiscoveryControl::new(),
            &mut |_| {},
        )
        .unwrap();
    let elapsed_ms = t0.elapsed().as_millis();
    (elapsed_ms, summary.accounts_discovered, summary.relationships_discovered)
}

fn summarize(label: &str, mut times_ms: Vec<u128>, accounts: usize, edges: usize) {
    times_ms.sort_unstable();
    let min = times_ms[0];
    let median = times_ms[times_ms.len() / 2];
    let max = times_ms[times_ms.len() - 1];
    println!(
        "{label} | accounts={accounts}, edges={edges} | reps={} | min={min}ms median={median}ms max={max}ms",
        times_ms.len()
    );
}

#[test]
fn deterministic_synthetic_graph_benchmarks() {
    println!(
        "Benchmark env: os={} arch={}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );

    for (num_accounts, edges_per_node) in [(500_usize, 3_usize), (2000_usize, 3_usize)] {
        let source = SyntheticBenchSource::build(num_accounts, edges_per_node, 0x5EED_2026);
        let max_accounts = num_accounts as i64;
        let max_edges = (num_accounts * edges_per_node) as i64;

        let mut mem_times = Vec::with_capacity(3);
        let mut mem_acc = 0;
        let mut mem_edges = 0;
        for _ in 0..3 {
            let db = Database::open_in_memory().unwrap();
            let (ms, a, e) = run_once(&db, &source, max_accounts, max_edges);
            mem_times.push(ms);
            mem_acc = a;
            mem_edges = e;
        }
        summarize(
            &format!("in-memory ({num_accounts}x{edges_per_node})"),
            mem_times,
            mem_acc,
            mem_edges,
        );

        let mut wal_times = Vec::with_capacity(3);
        let mut wal_acc = 0;
        let mut wal_edges = 0;
        for _ in 0..3 {
            let dir = TempDir::new().unwrap();
            let db = Database::open(dir.path().join("bench.sqlite")).unwrap();
            let (ms, a, e) = run_once(&db, &source, max_accounts, max_edges);
            wal_times.push(ms);
            wal_acc = a;
            wal_edges = e;
        }
        summarize(
            &format!("wal-file  ({num_accounts}x{edges_per_node})"),
            wal_times,
            wal_acc,
            wal_edges,
        );
    }
}
