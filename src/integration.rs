//! Fleet Coordinate Integration — the unified API
//!
//! FleetCoordinate is the single entry point for all fleet coordination algorithms.

use serde::{Deserialize, Serialize};

pub use crate::beam::{BeamSolver, JointEquilibrium, JointState, MultiSegmentBeam};
pub use crate::emergence::{EmergenceDetector, EmergenceResult};
pub use crate::graph::{FleetGraph, RigidityResult};
pub use crate::pythagorean48::{TrustTopology, TrustVector};
pub use crate::tile::{FleetTile, TileCoordination};
pub use crate::zhc::ZhcConsensus;

/// Unified fleet coordination configuration
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Config {
    pub equilibrium_tolerance: f64,
    pub zhc_tolerance: f64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            equilibrium_tolerance: 1e-6,
            zhc_tolerance: 0.5,
        }
    }
}

/// The unified fleet coordinate engine
#[derive(Clone)]
pub struct FleetCoordinate {
    config: Config,
    graph: FleetGraph,
    zhc: ZhcConsensus,
    beam: BeamSolver,
    trust: TrustTopology,
    tiles: Vec<TileCoordination>,
}

impl FleetCoordinate {
    pub fn new(config: Config) -> Self {
        Self {
            config: config.clone(),
            graph: FleetGraph::new(),
            zhc: ZhcConsensus::new(config.zhc_tolerance),
            beam: BeamSolver::new(config.equilibrium_tolerance),
            trust: TrustTopology::new(),
            tiles: Vec::new(),
        }
    }

    /// False if the id is already there. The agent has no state until
    /// [`Self::set_state`] gives it one.
    pub fn add_agent(&mut self, id: u64, position: [f64; 2], capabilities: Vec<String>) -> bool {
        let added = self.graph.add_agent(id, position, capabilities);
        if added {
            self.zhc.add_tile(id, [0.0; 3], vec![]);
        }
        added
    }

    /// The direction this agent currently holds. False for an unknown id.
    pub fn set_state(&mut self, id: u64, state: [f64; 3]) -> bool {
        self.zhc.set_state(id, state)
    }

    /// Join two different known agents. False otherwise, or if already joined.
    pub fn add_trust_edge(&mut self, a: u64, b: u64) -> bool {
        let added = self.graph.add_edge(a, b);
        if added {
            self.zhc.add_neighbors(a, b);
        }
        added
    }

    pub fn analyze(&self) -> FleetAnalysisReport {
        let rigidity = self.graph.check_laman_rigidity();
        let zhc_consensus = self.zhc.run_consensus();
        let emergence = EmergenceDetector::detect(rigidity.V, rigidity.E, self.graph.components());
        let fleet_theorem = FleetTheoremResult {
            is_laman_rigid: rigidity.is_minimally_rigid,
            states_consistent: zhc_consensus.is_consistent,
            all_checks_passed: rigidity.is_minimally_rigid && zhc_consensus.is_consistent,
        };
        FleetAnalysisReport {
            rigidity,
            zhc_consensus,
            emergence,
            config: self.config.clone(),
            fleet_theorem,
        }
    }

    pub fn trust_encoder(&self) -> &TrustTopology {
        &self.trust
    }

    pub fn beam_solver(&self) -> &BeamSolver {
        &self.beam
    }

    /// False if the room already holds a tile with this question.
    pub fn add_tile(&mut self, room: String, tile: FleetTile) -> bool {
        if let Some(c) = self.tiles.iter_mut().find(|c| c.room == room) {
            c.add_tile(tile)
        } else {
            let mut coord = TileCoordination::new(room);
            let added = coord.add_tile(tile);
            self.tiles.push(coord);
            added
        }
    }

    pub fn agent_count(&self) -> usize {
        self.graph.V()
    }

    pub fn edge_count(&self) -> usize {
        self.graph.E()
    }
}

impl Default for FleetCoordinate {
    fn default() -> Self {
        Self::new(Config::default())
    }
}

/// Complete fleet analysis report
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FleetAnalysisReport {
    pub rigidity: RigidityResult,
    pub zhc_consensus: crate::zhc::ConsensusResult,
    /// `None` only if the graph counts were impossible.
    pub emergence: Option<EmergenceResult>,
    pub config: Config,
    pub fleet_theorem: FleetTheoremResult,
}

/// Result of the Fleet Coordinate Theorem (provisional)
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FleetTheoremResult {
    /// The graph is a Laman graph: rigid with no spare edge.
    pub is_laman_rigid: bool,
    pub states_consistent: bool,
    /// Both of the above.
    pub all_checks_passed: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_three_agent_triangle_self_coordinating() {
        let mut fleet = FleetCoordinate::new(Config::default());
        fleet.add_agent(1, [0.0, 0.0], vec![]);
        fleet.add_agent(2, [1.0, 0.0], vec![]);
        fleet.add_agent(3, [0.5, 0.87], vec![]);
        fleet.add_trust_edge(1, 2);
        fleet.add_trust_edge(2, 3);
        fleet.add_trust_edge(3, 1);
        let report = fleet.analyze();
        assert!(report.fleet_theorem.is_laman_rigid);
    }

    #[test]
    fn test_trust_encoding_batch() {
        let fleet = FleetCoordinate::new(Config::default());
        let batch = fleet
            .trust_encoder()
            .encode_batch(&[[0.6, 0.8], [0.8, 0.6], [-0.6, 0.8]])
            .unwrap();
        assert_eq!(batch.len(), 3);
    }
}
