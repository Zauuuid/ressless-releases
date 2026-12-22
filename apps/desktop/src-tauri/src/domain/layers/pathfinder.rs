use std::collections::{HashMap, HashSet, VecDeque};

use crate::domain::entities::RelationshipDirection;
use crate::domain::layers::{
    compose_path_verification, FreshnessState, ConnectionPath, PathEdgeEvidence,
    PathVerificationStatus,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphEdge {
    pub relationship_id: String,
    pub source_account_id: String,
    pub target_account_id: String,
    pub relationship_type: String,
    pub direction: RelationshipDirection,
    pub freshness: FreshnessState,
    pub observed_at: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredPath {
    pub nodes: Vec<String>,
    pub edges: Vec<PathEdgeEvidence>,
    pub verification_status: PathVerificationStatus,
}

/// Finds up to `max_paths` shortest simple directed paths from `start` to `end`
/// respecting true edge direction (`source_account_id -> target_account_id`).
/// Never traverses a directed edge in reverse.
pub fn find_directed_paths(
    edges: &[GraphEdge],
    start: &str,
    end: &str,
    max_paths: usize,
    max_hops: usize,
) -> Vec<DiscoveredPath> {
    find_k_shortest_paths(edges, start, end, max_paths, max_hops, false)
}

/// Finds up to `max_paths` shortest simple undirected proximity paths between `start` and `end`,
/// recording `traversal_dir` (`"forward"` or `"reverse"`) on each edge.
pub fn find_proximity_paths(
    edges: &[GraphEdge],
    start: &str,
    end: &str,
    max_paths: usize,
    max_hops: usize,
) -> Vec<DiscoveredPath> {
    find_k_shortest_paths(edges, start, end, max_paths, max_hops, true)
}

/// Computes ranked sets of vertex-disjoint intermediate-node paths for a given `PathKind` slice.
/// Returns `(group_rank, Vec<path_id>)` sorted by largest independent set first.
pub fn compute_independent_path_groups(
    paths: &[ConnectionPath],
    max_groups: usize,
) -> Vec<(i64, Vec<String>)> {
    if paths.is_empty() || max_groups == 0 {
        return Vec::new();
    }

    let mut ordered: Vec<&ConnectionPath> = paths.iter().collect();
    ordered.sort_by(|a, b| {
        a.hop_count
            .cmp(&b.hop_count)
            .then_with(|| a.id.cmp(&b.id))
    });

    let mut groups: Vec<Vec<String>> = Vec::new();
    let mut seen_sets: HashSet<Vec<String>> = HashSet::new();

    // Seed with each path as a starting anchor to uncover distinct maximal disjoint sets.
    for seed_idx in 0..ordered.len() {
        let mut chosen_ids: Vec<String> = Vec::new();
        let mut used_intermediates: HashSet<String> = HashSet::new();

        let seed = ordered[seed_idx];
        let seed_inter = intermediate_nodes(&seed.nodes);
        for n in &seed_inter {
            used_intermediates.insert(n.clone());
        }
        chosen_ids.push(seed.id.clone());

        for (idx, candidate) in ordered.iter().enumerate() {
            if idx == seed_idx {
                continue;
            }
            let cand_inter = intermediate_nodes(&candidate.nodes);
            if cand_inter.iter().all(|n| !used_intermediates.contains(n)) {
                for n in cand_inter {
                    used_intermediates.insert(n);
                }
                chosen_ids.push(candidate.id.clone());
            }
        }

        let mut canonical = chosen_ids.clone();
        canonical.sort();
        if seen_sets.insert(canonical) {
            groups.push(chosen_ids);
        }
    }

    groups.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    groups.truncate(max_groups);

    groups
        .into_iter()
        .enumerate()
        .map(|(i, ids)| ((i + 1) as i64, ids))
        .collect()
}

fn intermediate_nodes(nodes: &[String]) -> Vec<String> {
    if nodes.len() <= 2 {
        return Vec::new();
    }
    nodes[1..nodes.len() - 1].to_vec()
}

fn find_k_shortest_paths(
    edges: &[GraphEdge],
    start: &str,
    end: &str,
    max_paths: usize,
    max_hops: usize,
    allow_reverse: bool,
) -> Vec<DiscoveredPath> {
    if max_paths == 0 || max_hops == 0 || start == end {
        return Vec::new();
    }

    let adj = build_adjacency(edges, allow_reverse);
    let mut result: Vec<DiscoveredPath> = Vec::new();
    let mut result_keys: HashSet<Vec<String>> = HashSet::new();
    let mut candidates: Vec<DiscoveredPath> = Vec::new();
    let mut candidate_keys: HashSet<Vec<String>> = HashSet::new();

    let empty_nodes = HashSet::new();
    let empty_edges = HashSet::new();
    let Some(first) = bfs_shortest_path(&adj, start, end, max_hops, &empty_nodes, &empty_edges)
    else {
        return Vec::new();
    };

    result_keys.insert(path_key(&first));
    result.push(first);

    // Yen's K-Shortest Simple Paths
    for k in 1..max_paths {
        let prev = &result[k - 1];
        for spur_idx in 0..prev.edges.len() {
            let spur_node = &prev.nodes[spur_idx];
            let root_nodes = &prev.nodes[..=spur_idx];
            let root_edges = &prev.edges[..spur_idx];

            let mut forbidden_nodes: HashSet<String> =
                root_nodes[..spur_idx].iter().cloned().collect();
            // Do not allow revisiting spur_node or earlier root nodes in spur path.
            forbidden_nodes.insert(spur_node.clone());

            let mut forbidden_edges: HashSet<String> = HashSet::new();
            for p in &result {
                if p.nodes.len() > spur_idx
                    && p.nodes[..=spur_idx] == *root_nodes
                    && let Some(edge) = p.edges.get(spur_idx)
                {
                    forbidden_edges.insert(edge.relationship_id.clone());
                }
            }

            let remaining_hops = max_hops.saturating_sub(root_edges.len());
            if remaining_hops == 0 {
                continue;
            }

            if let Some(spur_path) = bfs_shortest_path(
                &adj,
                spur_node,
                end,
                remaining_hops,
                &forbidden_nodes,
                &forbidden_edges,
            ) {
                let mut total_nodes = root_nodes[..spur_idx].to_vec();
                total_nodes.extend(spur_path.nodes);

                let mut total_edges = root_edges.to_vec();
                total_edges.extend(spur_path.edges);

                let freshness_list: Vec<FreshnessState> =
                    total_edges.iter().map(|e| e.freshness).collect();
                let combined = DiscoveredPath {
                    nodes: total_nodes,
                    edges: total_edges,
                    verification_status: compose_path_verification(&freshness_list),
                };

                let key = path_key(&combined);
                if !result_keys.contains(&key) && candidate_keys.insert(key) {
                    candidates.push(combined);
                }
            }
        }

        if candidates.is_empty() {
            break;
        }

        candidates.sort_by(|a, b| {
            a.edges
                .len()
                .cmp(&b.edges.len())
                .then_with(|| a.nodes.cmp(&b.nodes))
        });

        let best = candidates.remove(0);
        let key = path_key(&best);
        candidate_keys.remove(&key);
        result_keys.insert(key);
        result.push(best);
    }

    result
}

#[derive(Debug, Clone)]
struct AdjEntry<'a> {
    next_node: &'a str,
    edge: &'a GraphEdge,
    traversal_dir: &'static str,
}

fn build_adjacency<'a>(
    edges: &'a [GraphEdge],
    allow_reverse: bool,
) -> HashMap<&'a str, Vec<AdjEntry<'a>>> {
    let mut adj: HashMap<&'a str, Vec<AdjEntry<'a>>> = HashMap::new();
    for edge in edges {
        adj.entry(edge.source_account_id.as_str())
            .or_default()
            .push(AdjEntry {
                next_node: edge.target_account_id.as_str(),
                edge,
                traversal_dir: "forward",
            });
        if allow_reverse || edge.direction == RelationshipDirection::Undirected {
            adj.entry(edge.target_account_id.as_str())
                .or_default()
                .push(AdjEntry {
                    next_node: edge.source_account_id.as_str(),
                    edge,
                    traversal_dir: if edge.direction == RelationshipDirection::Undirected {
                        "undirected"
                    } else {
                        "reverse"
                    },
                });
        }
    }
    for list in adj.values_mut() {
        list.sort_by(|a, b| {
            a.next_node
                .cmp(b.next_node)
                .then_with(|| a.edge.relationship_id.cmp(&b.edge.relationship_id))
        });
    }
    adj
}

fn bfs_shortest_path(
    adj: &HashMap<&str, Vec<AdjEntry<'_>>>,
    start: &str,
    end: &str,
    max_hops: usize,
    forbidden_nodes: &HashSet<String>,
    forbidden_edges: &HashSet<String>,
) -> Option<DiscoveredPath> {
    let mut queue: VecDeque<(&str, usize)> = VecDeque::new();
    let mut visited: HashSet<&str> = HashSet::new();
    let mut parent: HashMap<&str, (&str, &GraphEdge, &'static str)> = HashMap::new();

    queue.push_back((start, 0));
    visited.insert(start);

    while let Some((curr, depth)) = queue.pop_front() {
        if curr == end {
            let mut rev_nodes = vec![end.to_string()];
            let mut rev_edges = Vec::new();
            let mut cursor = end;
            while let Some(&(prev, edge, dir)) = parent.get(cursor) {
                rev_edges.push(PathEdgeEvidence {
                    relationship_id: edge.relationship_id.clone(),
                    source_account_id: edge.source_account_id.clone(),
                    target_account_id: edge.target_account_id.clone(),
                    relationship_type: edge.relationship_type.clone(),
                    traversal_dir: dir.to_string(),
                    freshness: edge.freshness,
                    observed_at: edge.observed_at.clone(),
                    source: edge.source.clone(),
                });
                rev_nodes.push(prev.to_string());
                cursor = prev;
            }
            rev_nodes.reverse();
            rev_edges.reverse();
            let freshness_list: Vec<FreshnessState> =
                rev_edges.iter().map(|e| e.freshness).collect();
            return Some(DiscoveredPath {
                nodes: rev_nodes,
                edges: rev_edges,
                verification_status: compose_path_verification(&freshness_list),
            });
        }

        if depth >= max_hops {
            continue;
        }

        if let Some(neighbors) = adj.get(curr) {
            for entry in neighbors {
                if forbidden_edges.contains(&entry.edge.relationship_id) {
                    continue;
                }
                if entry.next_node != end && forbidden_nodes.contains(entry.next_node) {
                    continue;
                }
                if visited.insert(entry.next_node) {
                    parent.insert(entry.next_node, (curr, entry.edge, entry.traversal_dir));
                    queue.push_back((entry.next_node, depth + 1));
                }
            }
        }
    }

    None
}

fn path_key(p: &DiscoveredPath) -> Vec<String> {
    let mut k = p.nodes.clone();
    k.push("|".to_string());
    for e in &p.edges {
        k.push(format!("{}:{}", e.relationship_id, e.traversal_dir));
    }
    k
}
