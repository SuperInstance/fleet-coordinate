//! Fleet Constraint Graph — Laman Rigidity + H¹ Cohomology
//!
//! Laman's theorem (1867): A graph with V vertices is generically rigid in 2D
//! iff it has exactly 2V-3 edges and every subgraph with v' vertices has
//! at most 2v'-3 edges.
//!
//! Key caveat: Laman's theorem establishes the edge count condition (E=2V-3 for generic rigidity in 2D) and the subgraph condition (every subgraph has at most 2v'-3 edges), but does NOT place an upper bound on vertex degree. A Laman graph can have vertices of arbitrarily high degree.
//!
//! This maps directly to fleet coordination:
//! - Vertices = agents
//! - Edges = trust/communication links
//! - Rigid graph = provably self-coordinating fleet (no central coordinator)
//!
//! H¹ dimension = number of independent cycles = number of redundant
//! constraint paths = "emergence" in the network.

#![allow(non_snake_case)]
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// One agent in the fleet
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FleetAgent {
    pub id: u64,
    pub position: [f64; 2],
    pub neighbors: Vec<u64>,
    pub capabilities: Vec<String>,
}

/// The fleet constraint graph
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(try_from = "SavedGraph")]
pub struct FleetGraph {
    agents: Vec<FleetAgent>,
    /// O(1) agent lookup by ID — mirrors FM's tile_index pattern
    agent_index: HashMap<u64, usize>,
    adjacency: HashMap<u64, HashSet<u64>>,
    edge_count: usize,
}

impl FleetGraph {
    pub fn new() -> Self {
        Self {
            agents: Vec::new(),
            agent_index: HashMap::new(),
            adjacency: HashMap::new(),
            edge_count: 0,
        }
    }

    /// Returns false, changing nothing, if the id is already there.
    pub fn add_agent(&mut self, id: u64, position: [f64; 2], capabilities: Vec<String>) -> bool {
        if self.adjacency.contains_key(&id) {
            return false;
        }
        self.adjacency.insert(id, HashSet::new());
        self.agent_index.insert(id, self.agents.len());
        self.agents.push(FleetAgent {
            id,
            position,
            neighbors: vec![],
            capabilities,
        });
        true
    }

    /// Returns false, changing nothing, unless `a` and `b` are two different
    /// known agents not yet joined.
    pub fn add_edge(&mut self, a: u64, b: u64) -> bool {
        let (Some(&ia), Some(&ib)) = (self.agent_index.get(&a), self.agent_index.get(&b)) else {
            return false;
        };
        if a == b || !self.adjacency.entry(a).or_default().insert(b) {
            return false;
        }
        self.adjacency.entry(b).or_default().insert(a);
        self.agents[ia].neighbors.push(b);
        self.agents[ib].neighbors.push(a);
        self.edge_count += 1;
        true
    }

    pub fn V(&self) -> usize {
        self.agents.len()
    }

    pub fn E(&self) -> usize {
        self.edge_count
    }

    /// Check Laman rigidity condition
    ///
    /// A graph is generically rigid (2D) iff:
    /// 1. E = 2V - 3 (approximately — allow 5% tolerance for boundary cases)
    /// 2. Every subgraph with v' vertices has E' ≤ 2v' - 3
    ///
    /// For small graphs (V < 3), just check main condition.
    /// Number of connected components.
    pub fn components(&self) -> usize {
        let mut seen = vec![false; self.agents.len()];
        let mut count = 0;
        for start in 0..self.agents.len() {
            if seen[start] {
                continue;
            }
            count += 1;
            seen[start] = true;
            let mut stack = vec![start];
            while let Some(v) = stack.pop() {
                for n in &self.agents[v].neighbors {
                    let w = self.agent_index[n];
                    if !seen[w] {
                        seen[w] = true;
                        stack.push(w);
                    }
                }
            }
        }
        count
    }

    /// Generic rigidity in the plane by the (2,3) pebble game (Jacobs and
    /// Hendrickson, 1997). It looks only at which agents are joined, not at
    /// their positions.
    pub fn check_laman_rigidity(&self) -> RigidityResult {
        let v = self.agents.len();
        let e = self.edge_count;
        let independent = pebble_game(
            v,
            self.agents.iter().enumerate().flat_map(|(i, a)| {
                a.neighbors
                    .iter()
                    .map(move |n| (i, self.agent_index[n]))
                    .filter(|&(i, j)| i < j)
            }),
        );
        let expected = if v < 2 { 0 } else { 2 * v - 3 };
        let is_rigid = v > 0 && independent == expected;
        RigidityResult {
            is_rigid,
            is_minimally_rigid: is_rigid && e == expected,
            V: v,
            E: e,
            expected_E: expected,
            h1_dimension: (e + self.components()).saturating_sub(v),
            max_neighbors: self.max_neighbors(),
        }
    }

    pub fn max_neighbors(&self) -> usize {
        self.agents
            .iter()
            .map(|a| a.neighbors.len())
            .max()
            .unwrap_or(0)
    }

    /// Get agent by ID — O(1) via HashMap index
    pub fn get_agent(&self, id: u64) -> Option<&FleetAgent> {
        self.agent_index
            .get(&id)
            .and_then(|&idx| self.agents.get(idx))
    }

    /// Get neighbors of an agent
    pub fn get_neighbors(&self, id: u64) -> Vec<u64> {
        self.adjacency
            .get(&id)
            .map(|s| s.iter().copied().collect::<Vec<u64>>())
            .unwrap_or_default()
    }
}

impl Default for FleetGraph {
    fn default() -> Self {
        Self::new()
    }
}

/// Result of rigidity analysis
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RigidityResult {
    /// True if graph is generically rigid (2D)
    /// Generically rigid: no part can flex.
    pub is_rigid: bool,
    /// Rigid with no spare edge (a Laman graph).
    pub is_minimally_rigid: bool,
    pub V: usize,
    pub E: usize,
    pub expected_E: usize,
    /// H¹ dimension = number of independent cycles
    pub h1_dimension: usize,
    /// Agent IDs of over-constrained subgraphs
    /// Maximum neighbor count across all agents
    pub max_neighbors: usize,
}

/// Number of independent edges in the (2,3) sparsity sense.
fn pebble_game(v: usize, edges: impl Iterator<Item = (usize, usize)>) -> usize {
    let mut pebbles = vec![2u8; v];
    // Accepted edges, directed away from the vertex whose pebble covers them.
    let mut out: Vec<Vec<usize>> = vec![Vec::new(); v];
    let mut accepted = 0;
    let full = (2 * v).saturating_sub(3);
    for (a, b) in edges {
        if accepted >= full {
            break;
        }
        while pebbles[a] + pebbles[b] < 4 {
            if !(pebbles[a] < 2 && fetch(a, b, &mut pebbles, &mut out))
                && !(pebbles[b] < 2 && fetch(b, a, &mut pebbles, &mut out))
            {
                break;
            }
        }
        if pebbles[a] + pebbles[b] == 4 {
            pebbles[a] -= 1;
            out[a].push(b);
            accepted += 1;
        }
    }
    accepted
}

/// Move one free pebble to `root` along a directed path that avoids `other`.
fn fetch(root: usize, other: usize, pebbles: &mut [u8], out: &mut [Vec<usize>]) -> bool {
    let mut parent = vec![usize::MAX; pebbles.len()];
    parent[root] = root;
    parent[other] = other;
    let mut stack = vec![root];
    while let Some(x) = stack.pop() {
        for i in 0..out[x].len() {
            let y = out[x][i];
            if parent[y] != usize::MAX {
                continue;
            }
            parent[y] = x;
            if pebbles[y] > 0 {
                pebbles[y] -= 1;
                pebbles[root] += 1;
                let mut at = y;
                while at != root {
                    let from = parent[at];
                    if let Some(k) = out[from].iter().position(|&n| n == at) {
                        out[from].swap_remove(k);
                    }
                    out[at].push(from);
                    at = from;
                }
                return true;
            }
            stack.push(y);
        }
    }
    false
}

/// What a saved graph is rebuilt from, so that a loaded graph is consistent.
#[derive(Deserialize)]
struct SavedGraph {
    agents: Vec<FleetAgent>,
}

impl TryFrom<SavedGraph> for FleetGraph {
    type Error = String;
    fn try_from(saved: SavedGraph) -> Result<Self, String> {
        let mut graph = FleetGraph::new();
        for a in &saved.agents {
            if !graph.add_agent(a.id, a.position, a.capabilities.clone()) {
                return Err(format!("agent {} appears twice", a.id));
            }
        }
        for a in &saved.agents {
            for &n in &a.neighbors {
                if n == a.id || !graph.agent_index.contains_key(&n) {
                    return Err(format!("agent {} has a bad neighbour {n}", a.id));
                }
                graph.add_edge(a.id, n);
            }
        }
        Ok(graph)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_laman_rigid_triangle() {
        // 3 agents, 3 edges (K3) — 2*3-3 = 3 ✓
        let mut graph = FleetGraph::new();
        graph.add_agent(1, [0.0, 0.0], vec![]);
        graph.add_agent(2, [1.0, 0.0], vec![]);
        graph.add_agent(3, [0.5, 0.87], vec![]);
        graph.add_edge(1, 2);
        graph.add_edge(2, 3);
        graph.add_edge(3, 1);

        let result = graph.check_laman_rigidity();
        assert!(result.is_rigid);
        assert_eq!(result.V, 3);
        assert_eq!(result.E, 3);
        assert_eq!(result.max_neighbors, 2);
    }

    #[test]
    fn test_laman_indeterminate_square() {
        // 4 agents, 4 edges (square) — 2*4-3 = 5, we have 4 — not rigid
        let mut graph = FleetGraph::new();
        graph.add_agent(1, [0.0, 0.0], vec![]);
        graph.add_agent(2, [1.0, 0.0], vec![]);
        graph.add_agent(3, [1.0, 1.0], vec![]);
        graph.add_agent(4, [0.0, 1.0], vec![]);
        graph.add_edge(1, 2);
        graph.add_edge(2, 3);
        graph.add_edge(3, 4);
        graph.add_edge(4, 1);

        let result = graph.check_laman_rigidity();
        assert!(!result.is_rigid);
        assert_eq!(result.max_neighbors, 2);
    }

    #[test]
    fn test_k12_complete_graph() {
        // K12: 12 agents, 12*11/2 = 66 edges
        // 2V-3 = 21, but K12 has 66 > 21 — over-constrained
        let mut graph = FleetGraph::new();
        for i in 0..12 {
            graph.add_agent(i as u64, [i as f64, 0.0], vec![]);
        }
        for i in 0..12 {
            for j in (i + 1)..12 {
                graph.add_edge(i as u64, j as u64);
            }
        }

        let result = graph.check_laman_rigidity();
        // Rigid, with edges to spare.
        assert!(result.is_rigid);
        assert!(!result.is_minimally_rigid);
        assert_eq!(result.max_neighbors, 11);
    }

    #[test]
    fn test_h1_dimension_cycle() {
        // Triangle: 3 vertices, 3 edges → H1 = E-V+1 = 3-3+1 = 1 (one independent cycle)
        let mut graph = FleetGraph::new();
        graph.add_agent(0, [0.0, 0.0], vec![]);
        graph.add_agent(1, [1.0, 0.0], vec![]);
        graph.add_agent(2, [0.0, 1.0], vec![]);
        graph.add_edge(0, 1);
        graph.add_edge(1, 2);
        graph.add_edge(2, 0);

        let result = graph.check_laman_rigidity();
        assert_eq!(result.h1_dimension, 1);
        assert!(result.is_rigid); // K3 is Laman-rigid
    }

    #[test]
    fn test_o1_agent_lookup() {
        // Prove O(1) lookup via HashMap index (not iter().find())
        let mut graph = FleetGraph::new();
        for i in 0..100 {
            graph.add_agent(i, [i as f64, 0.0], vec![format!("cap_{}", i)]);
        }
        // O(1) lookup: constant time regardless of position
        let start = std::time::Instant::now();
        for i in 0..100 {
            let agent = graph.get_agent(i);
            assert!(agent.is_some());
            assert_eq!(agent.unwrap().id, i);
        }
        let elapsed = start.elapsed();
        // Should be very fast (< 1ms for 100 lookups)
        assert!(
            elapsed.as_secs_f64() < 0.001,
            "O(1) lookup took {}s for 100 agents",
            elapsed.as_secs_f64()
        );
    }

    #[test]
    fn test_o1_lookup_not_found() {
        let mut graph = FleetGraph::new();
        graph.add_agent(42, [0.0, 0.0], vec![]);
        assert!(graph.get_agent(999).is_none());
    }

    #[test]
    fn test_agent_index_consistency() {
        // Ensure index stays consistent after adding many agents
        let mut graph = FleetGraph::new();
        for i in 0..50 {
            graph.add_agent(i * 2, [i as f64, 0.0], vec![]);
        }
        for i in 0..50 {
            let agent = graph
                .get_agent(i * 2)
                .unwrap_or_else(|| panic!("agent {} should exist", i * 2));
            assert_eq!(agent.id, i * 2);
        }
    }
}
