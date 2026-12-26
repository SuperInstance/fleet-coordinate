//! Agreement check between neighbouring state directions. It compares dot
//! products of unit vectors; it does not compute holonomy.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// Re-export from holonomy-consensus if available, else inline a minimal version
pub use crate::graph::FleetGraph;

/// Result of a ZHC consensus round
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ConsensusResult {
    /// True if all tiles are locally consistent (zero holonomy)
    pub is_consistent: bool,
    /// Sum of squared deviations from identity (0 = perfect consistency)
    /// Share of tiles in conflict; `None` when there are no tiles.
    pub deviation: Option<f64>,
    /// Tiles that voted CONFLICT (if any)
    pub conflicted_tiles: Vec<u64>,
    /// Tiles that could not be judged: no usable state, or a neighbour without one.
    pub unknown_tiles: Vec<u64>,
    /// Information content: I = -log|Hol(γ)| per cycle
    pub information_bits: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ZhcTile {
    pub id: u64,
    /// Local constraint state (unknown, but gradient is computable)
    pub state: [f64; 3],
    pub neighbors: Vec<u64>,
    pub cycle_id: Option<u64>,
}

/// Unit vector, or `None` for a zero or non-finite state.
fn direction(state: [f64; 3]) -> Option<[f64; 3]> {
    let big = state.iter().fold(0.0_f64, |m, x| m.max(x.abs()));
    if state.iter().any(|x| !x.is_finite()) || big == 0.0 {
        return None;
    }
    let s = state.map(|x| x / big);
    let mag = s.iter().map(|x| x * x).sum::<f64>().sqrt();
    Some(s.map(|x| x / mag))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ZhcConsensus {
    tolerance: f64,
    tiles: HashMap<u64, ZhcTile>,
}

impl ZhcConsensus {
    /// `tolerance` is the cosine two neighbouring states must exceed to agree.
    pub fn new(tolerance: f64) -> Self {
        Self {
            tolerance,
            tiles: HashMap::new(),
        }
    }

    /// Add a tile, or replace the one with this id.
    pub fn add_tile(&mut self, id: u64, state: [f64; 3], neighbors: Vec<u64>) {
        self.tiles.insert(
            id,
            ZhcTile {
                id,
                state,
                neighbors,
                cycle_id: None,
            },
        );
    }

    /// Set the state of an existing tile. False if there is none.
    pub fn set_state(&mut self, id: u64, state: [f64; 3]) -> bool {
        self.tiles.get_mut(&id).map(|t| t.state = state).is_some()
    }

    /// Join two existing tiles, keeping their states.
    pub fn add_neighbors(&mut self, a: u64, b: u64) -> bool {
        if a == b || !self.tiles.contains_key(&a) || !self.tiles.contains_key(&b) {
            return false;
        }
        for (x, y) in [(a, b), (b, a)] {
            if let Some(t) = self.tiles.get_mut(&x) {
                if !t.neighbors.contains(&y) {
                    t.neighbors.push(y);
                }
            }
        }
        true
    }

    /// `is_consistent` is true only when there is at least one tile and every
    /// tile was judged and agrees with all its neighbours.
    pub fn run_consensus(&self) -> ConsensusResult {
        let mut conflicted = Vec::new();
        let mut unknown = Vec::new();
        let mut aligned = 0usize;

        for (&id, tile) in &self.tiles {
            let own = direction(tile.state);
            let others: Vec<Option<[f64; 3]>> = tile
                .neighbors
                .iter()
                .map(|n| self.tiles.get(n).and_then(|t| direction(t.state)))
                .collect();
            let disagrees = |o: &[f64; 3]| {
                own.is_some_and(|g| {
                    let dot = g[0] * o[0] + g[1] * o[1] + g[2] * o[2];
                    dot.is_nan() || self.tolerance.is_nan() || dot <= self.tolerance
                })
            };
            if others.iter().flatten().any(disagrees) {
                conflicted.push(id);
            } else if own.is_none() || others.iter().any(Option::is_none) {
                unknown.push(id);
            } else {
                aligned += 1;
            }
        }
        conflicted.sort_unstable();
        unknown.sort_unstable();

        let total = self.tiles.len();
        ConsensusResult {
            is_consistent: total > 0 && aligned == total,
            deviation: (total > 0).then_some(conflicted.len() as f64 / total as f64),
            information_bits: if aligned > 0 {
                (aligned as f64).log2()
            } else {
                0.0
            },
            conflicted_tiles: conflicted,
            unknown_tiles: unknown,
        }
    }

    pub fn tile_count(&self) -> usize {
        self.tiles.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_zhc_perfect_alignment() {
        let mut zhc = ZhcConsensus::new(0.5);
        // Three tiles with identical gradient = perfectly consistent
        zhc.add_tile(1, [0.6, 0.8, 0.0], vec![2, 3]);
        zhc.add_tile(2, [0.6, 0.8, 0.0], vec![1, 3]);
        zhc.add_tile(3, [0.6, 0.8, 0.0], vec![1, 2]);

        let result = zhc.run_consensus();
        assert!(result.is_consistent);
        assert!(result.conflicted_tiles.is_empty());
        assert!(result.deviation.unwrap() < 0.1);
    }

    #[test]
    fn test_zhc_detects_conflict() {
        let mut zhc = ZhcConsensus::new(0.5);
        // Tile 3 has a different gradient = conflict
        zhc.add_tile(1, [0.6, 0.8, 0.0], vec![2, 3]);
        zhc.add_tile(2, [0.6, 0.8, 0.0], vec![1, 3]);
        zhc.add_tile(3, [-0.8, 0.6, 0.0], vec![1, 2]); // different direction

        let result = zhc.run_consensus();
        assert!(!result.is_consistent);
        assert!(!result.conflicted_tiles.is_empty());
    }

    #[test]
    fn test_zeros_state_is_unknown() {
        let mut zhc = ZhcConsensus::new(0.5);
        // A zero state has no direction, so nothing was shown.
        zhc.add_tile(1, [0.0, 0.0, 0.0], vec![]);

        let result = zhc.run_consensus();
        assert!(!result.is_consistent);
        assert_eq!(result.unknown_tiles, vec![1]);
    }
}
