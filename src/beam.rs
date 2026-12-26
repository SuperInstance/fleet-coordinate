//! Beam Joint Equilibrium — spline-physics Phase D, re-exported for fleet-coordinate
//!
//! A multi-segment beam is a fleet of segment-agents joined at interior joints.
//! Joint equilibrium = all segment agents reach consensus on (T, M, y, θ) at each joint.
//!
//! The key insight: beam equilibrium IS a consensus problem in R⁴⁽ᴺ⁻¹⁾.
//! The "trust topology" is the joint adjacency graph. Consensus is reached
//! when the sheaf cohomology H⁰(S) is non-empty (global section exists).
//!
//! This module re-uses the multi_segment module from spline-physics via
//! the multi_agent/joint_debate module.

#![allow(non_snake_case)]
use serde::{Deserialize, Serialize};

// =====================================================================
// Re-exported types from spline-physics multi_segment module
// These would normally come from the spline-physics crate as a dependency
// =====================================================================

/// Boundary condition at a beam endpoint
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum BoundaryCondition {
    /// Fully fixed (displacement + slope = 0)
    Fixed,
    /// Free (zero internal force)
    Free,
    /// Pinned (displacement = 0, moment free)
    Pinned,
    /// Roller (one direction free)
    Roller,
    /// Prescribed displacement and/or slope
    Prescribed { y: f64, theta: f64 },
}

/// Material properties for beam segments
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Material {
    pub youngs_modulus: f64, // GPa
    pub density: f64,        // g/cm³
    pub yield_strength: f64, // MPa
}

impl Material {
    pub fn cedar() -> Self {
        Self {
            youngs_modulus: 6.0,
            density: 0.4,
            yield_strength: 40.0,
        }
    }
    pub fn oak() -> Self {
        Self {
            youngs_modulus: 12.0,
            density: 0.7,
            yield_strength: 80.0,
        }
    }
    pub fn fiberglass() -> Self {
        Self {
            youngs_modulus: 30.0,
            density: 2.0,
            yield_strength: 200.0,
        }
    }
    pub fn steel() -> Self {
        Self {
            youngs_modulus: 200.0,
            density: 7.8,
            yield_strength: 600.0,
        }
    }
}

/// Cross-sectional shape of a beam
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CrossSection {
    pub area: f64,   // mm²
    pub ix: f64,     // second moment of area, mm⁴
    pub radius: f64, // effective radius, mm
}

impl CrossSection {
    pub fn circular(r: f64) -> Self {
        Self {
            area: std::f64::consts::PI * r * r,
            ix: 0.25 * std::f64::consts::PI * r.powi(4),
            radius: r,
        }
    }
    pub fn rectangular(w: f64, h: f64) -> Self {
        Self {
            area: w * h,
            ix: w * h.powi(3) / 12.0,
            radius: (w.min(h) / 2.0),
        }
    }
}

/// One segment of a multi-segment beam
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SegmentConfig {
    pub id: usize,
    pub length: f64, // mm
    pub material: Material,
    pub section: CrossSection,
    pub left_bc: BoundaryCondition,
    pub right_bc: BoundaryCondition,
}

impl SegmentConfig {
    pub fn EI(&self) -> f64 {
        self.material.youngs_modulus * 1e3 * self.section.ix // N·mm²
    }
}

/// One interior joint connecting adjacent segments
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct JointConfig {
    pub left_segment_id: usize,
    pub right_segment_id: usize,
    pub equilibrium_tolerance: f64,
}

/// The full multi-segment beam problem
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MultiSegmentBeam {
    pub segments: Vec<SegmentConfig>,
    pub joints: Vec<JointConfig>,
    pub distributed_load: f64, // N/mm
}

impl MultiSegmentBeam {
    pub fn segment_count(&self) -> usize {
        self.segments.len()
    }
    pub fn joint_count(&self) -> usize {
        self.joints.len()
    }
}

/// The beam on both sides of an interior support. Moments are positive when
/// they sag, deflection and load are positive downwards.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct JointState {
    /// Shear force (N).
    pub T_left: f64,
    /// Bending moment (N mm).
    pub M_left: f64,
    /// Deflection (mm).
    pub y_left: f64,
    /// Slope (rad).
    pub theta_left: f64,
    pub T_right: f64,
    pub M_right: f64,
    pub y_right: f64,
    pub theta_right: f64,
}

impl JointState {
    /// Differences that must vanish at a support: moment, deflection and slope.
    /// The first entry, the shear jump, is the support reaction and need not.
    pub fn residual(&self) -> [f64; 4] {
        [
            self.T_left - self.T_right,
            self.M_left - self.M_right,
            self.y_left - self.y_right,
            self.theta_left - self.theta_right,
        ]
    }
    pub fn residual_norm(&self) -> f64 {
        let [_, m, y, t] = self.residual();
        (m * m + y * y + t * t).sqrt()
    }
    /// True when [`Self::residual_norm`] is below `tolerance`.
    pub fn consensus_reached(&self, tolerance: f64) -> bool {
        self.residual_norm() < tolerance
    }
    pub fn from_array(a: &[f64; 8]) -> Self {
        Self {
            T_left: a[0],
            M_left: a[1],
            y_left: a[2],
            theta_left: a[3],
            T_right: a[4],
            M_right: a[5],
            y_right: a[6],
            theta_right: a[7],
        }
    }
    pub fn to_array(&self) -> [f64; 8] {
        [
            self.T_left,
            self.M_left,
            self.y_left,
            self.theta_left,
            self.T_right,
            self.M_right,
            self.y_right,
            self.theta_right,
        ]
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct JointEquilibrium {
    pub joint_states: Vec<JointState>,
    /// The largest slope mismatch is below the solver's tolerance.
    pub consensus_reached: bool,
    /// Largest slope mismatch across a support (rad).
    pub final_residual_norm: f64,
}

/// Continuous beam on simple supports under a uniform load, by the
/// three-moment equation.
#[derive(Clone)]
pub struct BeamSolver {
    tolerance: f64,
}

impl BeamSolver {
    pub fn new(tolerance: f64) -> Self {
        Self { tolerance }
    }

    /// Segments must be in a row, joint `i` joining segments `i` and `i + 1`,
    /// with every end `Pinned` or `Roller`. Anything else is not supported.
    pub fn solve(&self, beam: &MultiSegmentBeam) -> Result<JointEquilibrium, String> {
        let n = beam.segments.len();
        if n < 2 || beam.joints.len() != n - 1 {
            return Err("need n segments joined by n - 1 joints, n at least 2".to_string());
        }
        if beam
            .joints
            .iter()
            .enumerate()
            .any(|(i, j)| j.left_segment_id != i || j.right_segment_id != i + 1)
        {
            return Err("not supported: joints must join neighbouring segments in order".into());
        }
        let supported = |b: &BoundaryCondition| {
            matches!(b, BoundaryCondition::Pinned | BoundaryCondition::Roller)
        };
        if beam
            .segments
            .iter()
            .any(|s| !supported(&s.left_bc) || !supported(&s.right_bc))
        {
            return Err("not supported: only Pinned or Roller ends".to_string());
        }
        let q = beam.distributed_load;
        let spans: Vec<(f64, f64)> = beam.segments.iter().map(|s| (s.length, s.EI())).collect();
        let positive = |x: f64| x.is_finite() && x > 0.0;
        if !q.is_finite() || spans.iter().any(|&(l, ei)| !positive(l) || !positive(ei)) {
            return Err("load must be finite; lengths and stiffnesses positive".to_string());
        }

        // Three-moment equation, solved by the tridiagonal (Thomas) algorithm.
        let flex: Vec<f64> = spans.iter().map(|&(l, ei)| l / ei).collect();
        let mut diag: Vec<f64> = (0..n - 1).map(|i| 2.0 * (flex[i] + flex[i + 1])).collect();
        let mut rhs: Vec<f64> = (0..n - 1)
            .map(|i| {
                let term = |k: usize| flex[k] * spans[k].0 * spans[k].0;
                -q / 4.0 * (term(i) + term(i + 1))
            })
            .collect();
        for i in 1..n - 1 {
            let f = flex[i] / diag[i - 1];
            diag[i] -= f * flex[i];
            rhs[i] -= f * rhs[i - 1];
        }
        // Moments at all n + 1 supports; the two outer ones are zero.
        let mut m = vec![0.0; n + 1];
        for i in (0..n - 1).rev() {
            m[i + 1] = (rhs[i] - flex[i + 1] * m[i + 2]) / diag[i];
        }

        let joint_states: Vec<JointState> = (1..n)
            .map(|k| {
                let (l1, ei1) = spans[k - 1];
                let (l2, ei2) = spans[k];
                JointState {
                    T_left: -q * l1 / 2.0 + (m[k] - m[k - 1]) / l1,
                    T_right: q * l2 / 2.0 + (m[k + 1] - m[k]) / l2,
                    M_left: m[k],
                    M_right: m[k],
                    y_left: 0.0,
                    y_right: 0.0,
                    theta_left: -q * l1.powi(3) / (24.0 * ei1)
                        - l1 * (m[k - 1] + 2.0 * m[k]) / (6.0 * ei1),
                    theta_right: q * l2.powi(3) / (24.0 * ei2)
                        + l2 * (2.0 * m[k] + m[k + 1]) / (6.0 * ei2),
                }
            })
            .collect();
        let worst = joint_states
            .iter()
            .map(|s| (s.theta_left - s.theta_right).abs())
            .fold(0.0_f64, f64::max);
        if joint_states
            .iter()
            .flat_map(JointState::to_array)
            .any(|x| !x.is_finite())
        {
            return Err("result does not fit in f64".to_string());
        }
        Ok(JointEquilibrium {
            consensus_reached: worst < self.tolerance,
            final_residual_norm: worst,
            joint_states,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_two_segment_beam() -> MultiSegmentBeam {
        let seg1 = SegmentConfig {
            id: 0,
            length: 1000.0,
            material: Material::oak(),
            section: CrossSection::circular(20.0),
            left_bc: BoundaryCondition::Pinned,
            right_bc: BoundaryCondition::Pinned,
        };
        let seg2 = SegmentConfig {
            id: 1,
            length: 1000.0,
            material: Material::oak(),
            section: CrossSection::circular(20.0),
            left_bc: BoundaryCondition::Pinned,
            right_bc: BoundaryCondition::Pinned,
        };
        MultiSegmentBeam {
            segments: vec![seg1, seg2],
            joints: vec![JointConfig {
                left_segment_id: 0,
                right_segment_id: 1,
                equilibrium_tolerance: 1e-6,
            }],
            distributed_load: 0.001, // N/mm
        }
    }

    #[test]
    fn test_two_segment_converges() {
        let beam = make_two_segment_beam();
        let solver = BeamSolver::new(1e-4);
        let result = solver.solve(&beam).unwrap();
        assert!(result.consensus_reached);
    }

    #[test]
    fn test_joint_state_residual() {
        let state = JointState {
            T_left: 1.0,
            M_left: 2.0,
            y_left: 3.0,
            theta_left: 4.0,
            T_right: 1.0,
            M_right: 2.0,
            y_right: 3.0,
            theta_right: 4.0, // perfect match
        };
        assert!(state.consensus_reached(1e-9));
    }
}
