//! Checks on a small agent graph: planar rigidity, agreement between
//! neighbouring state directions, a 48-direction table, and a continuous-beam solver.

pub mod beam;
pub mod emergence;
pub mod graph;
pub mod integration;
pub mod pythagorean48;
pub mod tile;
pub mod zhc;

// Re-export the primary types
pub use beam::{BeamSolver, JointEquilibrium, JointState, MultiSegmentBeam};
pub use emergence::{EmergenceDetector, EmergenceResult};
pub use graph::{FleetGraph, RigidityResult};
pub use integration::{Config, FleetCoordinate};
pub use pythagorean48::{TrustTopology, TrustVector};
pub use tile::{FleetTile, TileCoordination};
pub use zhc::{ConsensusResult, ZhcConsensus};

/// Maximum neighbors for rigidity (Laman's theorem: 2V-3)
pub const MAX_RIGID_NEIGHBORS: usize = 12;

/// Information content per trust vector (log₂ 48 ≈ 5.585 bits)
pub const TRUST_BITS_PER_VECTOR: f64 = 5.58496;
