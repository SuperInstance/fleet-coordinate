//! Counts edges and independent cycles, and says whether a graph has more
//! edges than a minimally rigid one needs.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EmergenceResult {
    /// Connected components.
    pub h0: usize,
    /// Independent cycles, `E - V + C`.
    pub h1: usize,
    /// More edges than `2V - 3`. A count, not a finding about behaviour.
    pub emergence_detected: bool,
    pub n_edges: usize,
    pub n_vertices: usize,
}

impl EmergenceResult {
    pub fn has_emergence(&self) -> bool {
        self.emergence_detected
    }
}

#[derive(Clone)]
pub struct EmergenceDetector;

impl EmergenceDetector {
    /// `None` when no simple graph has these counts.
    pub fn detect(
        n_vertices: usize,
        n_edges: usize,
        n_components: usize,
    ) -> Option<EmergenceResult> {
        let (v, e, c) = (n_vertices as u128, n_edges as u128, n_components as u128);
        if c > v || (c == 0) != (v == 0) {
            return None;
        }
        // At least V - C edges to join each part; at most a complete graph on
        // the largest part and nothing else.
        let largest = v + 1 - c.max(1);
        if e < v - c || (v > 0 && e > largest * (largest - 1) / 2) {
            return None;
        }
        Some(EmergenceResult {
            h0: n_components,
            h1: usize::try_from(e + c - v).ok()?,
            emergence_detected: v >= 2 && e > 2 * v - 3,
            n_edges,
            n_vertices,
        })
    }

    pub fn detect_graph<V: Into<usize>, E: Into<usize>>(v: V, e: E) -> Option<EmergenceResult> {
        Self::detect(v.into(), e.into(), 1)
    }

    /// A rough guess, from the counts alone, at whether a closer look is worth
    /// the time. False also when the graph is so dense that the answer is plain.
    pub fn preliminary_screen(v: usize, e: usize) -> bool {
        if v == 0 || e == 0 || e < v - 1 || e > v.saturating_mul(v - 1) / 8 {
            return false;
        }
        let rigid = if v >= 3 { v.saturating_mul(2) - 3 } else { 0 } as f64;
        let near = (rigid * 0.9) as usize..=(rigid * 1.1) as usize;
        !near.contains(&e)
    }

    /// For a connected graph.
    pub fn detect_beta(n_vertices: usize, n_edges: usize) -> Option<EmergenceResult> {
        Self::detect(n_vertices, n_edges, 1)
    }
}

#[cfg(test)]
#[allow(non_snake_case)]
mod tests {
    use super::*;

    #[test]
    fn test_no_emergence_isolated_nodes() {
        // 1024 isolated nodes, 0 edges → no edges > rigidity threshold → no emergence
        let result = EmergenceDetector::detect(1024, 0, 1024).unwrap();
        assert!(!result.emergence_detected);
    }

    #[test]
    fn test_emergence_in_complete_graph() {
        // K12: 12 nodes, 66 edges
        // Laman threshold = 2*12-3 = 21; E=66 >> 21 → over-rigid → emergence!
        let result = EmergenceDetector::detect(12, 66, 1).unwrap();
        assert!(result.emergence_detected);
    }

    #[test]
    fn test_emergence_threshold() {
        // Exactly Laman-rigid: E = 2V-3 = 2*12-3 = 21 → no overconstraint → no emergence
        let result = EmergenceDetector::detect(12, 21, 1).unwrap();
        assert!(!result.emergence_detected); // Rigidity without overconstraint

        // One extra edge: E = 22 > 21 → over-rigid → emergence detected
        let result = EmergenceDetector::detect(12, 22, 1).unwrap();
        assert!(result.emergence_detected);
    }

    #[test]
    fn test_laman_rigid_boundary() {
        // Laman-rigid: E = 2V-3 → exactly rigid, no overconstraint → no emergence
        for V in [3, 5, 10, 50] {
            let E = 2 * V - 3;
            let result = EmergenceDetector::detect(V, E, 1).unwrap();
            assert!(
                !result.emergence_detected,
                "V={V} E={E} should be exactly rigid, no emergence"
            );
        }
    }

    #[test]
    fn test_fleet_scenario() {
        // 1024 agents, 12000 connections → E=12000 >> 2*1024-3=2045 → massive emergence!
        let result = EmergenceDetector::detect(1024, 12000, 1).unwrap();
        assert!(result.emergence_detected);
    }

    #[test]
    fn test_beta_coefficient() {
        // β₁ = E - V + C (first Betti number)
        // For a cycle graph C_n: V=n, E=n, β₁ = n - n + 1 = 1 (one independent cycle)
        let result = EmergenceDetector::detect(10, 10, 1).unwrap();
        assert_eq!(result.h1, 1); // One independent cycle
    }

    #[test]
    fn test_preliminary_screen_empty() {
        // No vertices or edges → skip computation
        assert!(!EmergenceDetector::preliminary_screen(0, 0));
        assert!(!EmergenceDetector::preliminary_screen(100, 0));
        assert!(!EmergenceDetector::preliminary_screen(100, 0));
    }

    #[test]
    fn test_preliminary_screen_disconnected() {
        // E < V-1 → disconnected → no emergence possible
        assert!(!EmergenceDetector::preliminary_screen(10, 5)); // 5 < 9
        assert!(!EmergenceDetector::preliminary_screen(100, 50)); // 50 < 99
    }

    #[test]
    fn test_preliminary_screen_massively_overconnected() {
        // E > V*(V-1)/4 → definitely emergence → skip H¹
        assert!(!EmergenceDetector::preliminary_screen(10, 30)); // 30 > 10*9/4 = 22.5
    }

    #[test]
    fn test_preliminary_screen_laman_rigid_zone() {
        // E ≈ 2V-3 (±10%) → Laman-rigid zone → skip H¹
        // V=10 → 2*10-3=17, 10% tolerance: [15, 19]
        assert!(!EmergenceDetector::preliminary_screen(10, 17)); // exactly at threshold
        assert!(!EmergenceDetector::preliminary_screen(10, 15)); // lower bound
        assert!(!EmergenceDetector::preliminary_screen(10, 19)); // upper bound
    }

    #[test]
    fn test_preliminary_screen_needs_h1() {
        // E > 2V-3 but not massively over-connected → need H¹
        // V=20 → Laman upper bound ≈ 40, max_edges/4 = 47
        // E=44 is above Laman zone but below max_edges/4
        assert!(EmergenceDetector::preliminary_screen(20, 44));
        assert!(EmergenceDetector::preliminary_screen(50, 200)); // >97 (upper Laman) but <50*49/4=612
    }
}
