//! Checks against independent calculations.
use fleet_coordinate::beam::*;
use fleet_coordinate::tile::{glue_to_tile, tile_to_glue};
use fleet_coordinate::*;

fn graph(n: u64, edges: &[(u64, u64)]) -> FleetGraph {
    let mut g = FleetGraph::new();
    for i in 0..n {
        g.add_agent(i, [0.0, 0.0], vec![]);
    }
    for &(a, b) in edges {
        g.add_edge(a, b);
    }
    g
}

/// Laman's condition, checked on every vertex subset.
fn independent(n: u64, edges: &[(u64, u64)]) -> bool {
    (0u32..1 << n).all(|set| {
        let v = set.count_ones() as usize;
        let e = edges
            .iter()
            .filter(|&&(a, b)| set >> a & 1 == 1 && set >> b & 1 == 1)
            .count();
        v < 2 || e <= 2 * v - 3
    })
}

#[test]
fn pebble_game_matches_trying_every_subgraph() {
    let mut seed = 9u64;
    let mut rigid = 0;
    for case in 0..600 {
        let n = 2 + case % 5;
        let edges: Vec<(u64, u64)> = (0..n)
            .flat_map(|a| (a + 1..n).map(move |b| (a, b)))
            .filter(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                seed % 3 != 0
            })
            .collect();
        let need = 2 * n as usize - 3;
        // Rigid: some 2V-3 of the edges form a Laman graph.
        let expected = (0u32..1 << edges.len()).any(|mask| {
            mask.count_ones() as usize == need && {
                let pick: Vec<_> = (0..edges.len())
                    .filter(|i| mask >> i & 1 == 1)
                    .map(|i| edges[i])
                    .collect();
                independent(n, &pick)
            }
        });
        let found = graph(n, &edges).check_laman_rigidity();
        assert_eq!(found.is_rigid, expected, "{n} {edges:?}");
        assert_eq!(found.is_minimally_rigid, expected && edges.len() == need);
        rigid += usize::from(expected);
    }
    assert!(rigid > 50 && rigid < 550);
}

#[test]
fn opposite_states_are_a_conflict_and_missing_states_are_not_a_pass() {
    let mut fleet = FleetCoordinate::default();
    assert!(!fleet.analyze().zhc_consensus.is_consistent);
    fleet.add_agent(1, [0.0, 0.0], vec![]);
    fleet.add_agent(2, [0.0, 0.0], vec![]);
    fleet.add_trust_edge(1, 2);
    let report = fleet.analyze().zhc_consensus;
    assert_eq!(report.unknown_tiles, vec![1, 2]);
    assert!(!report.is_consistent);
    fleet.set_state(1, [1.0, 0.0, 0.0]);
    fleet.set_state(2, [-1.0, 0.0, 0.0]);
    let report = fleet.analyze();
    assert_eq!(report.zhc_consensus.conflicted_tiles, vec![1, 2]);
    assert!(!report.fleet_theorem.all_checks_passed);
}

#[test]
fn table_has_48_distinct_unit_directions() {
    let mut all = TrustVector::all_directions().to_vec();
    for &(a, b, c, d) in &all {
        let (a, b, c, d) = (i64::from(a), i64::from(b), i64::from(c), i64::from(d));
        assert_eq!(a * a * d * d + c * c * b * b, b * b * d * d);
    }
    all.sort();
    all.dedup();
    assert_eq!(all.len(), 48);
    for i in 0..48 {
        let (x, y) = TrustVector(i).to_f32().unwrap();
        assert_eq!(
            TrustVector::from_f32(3.0 * x, 3.0 * y),
            Some(TrustVector(i))
        );
    }
    assert_eq!(TrustVector(48).to_f32(), None);
    assert_eq!(TrustVector::from_f32(f32::NAN, 1.0), None);
}

#[test]
fn cycle_count_uses_the_components() {
    assert_eq!(EmergenceDetector::detect(4, 3, 2).unwrap().h1, 1);
    assert!(
        !EmergenceDetector::detect(2, 1, 1)
            .unwrap()
            .emergence_detected
    );
    assert!(EmergenceDetector::detect(3, 4, 1).is_none());
    assert!(EmergenceDetector::detect(3, 1, 1).is_none());
}

fn segment(id: usize, length: f64, r: f64) -> SegmentConfig {
    SegmentConfig {
        id,
        length,
        material: Material::oak(),
        section: CrossSection::circular(r),
        left_bc: BoundaryCondition::Pinned,
        right_bc: BoundaryCondition::Pinned,
    }
}

/// Deflection at the far support, by integrating M/EI twice from the near one,
/// and the slopes at both ends.
fn integrate(l: f64, ei: f64, q: f64, m0: f64, m1: f64) -> (f64, f64) {
    let n = 2000;
    let h = l / f64::from(n);
    let moment = |x: f64| m0 + (m1 - m0) * x / l + q * x * (l - x) / 2.0;
    let (mut slope, mut drop) = (0.0, 0.0);
    for i in 0..n {
        let k = -moment((f64::from(i) + 0.5) * h) / ei;
        drop += slope * h + k * h * h / 2.0;
        slope += k * h;
    }
    let first = -drop / l;
    (first, first + slope)
}

#[test]
fn beam_slopes_agree_with_numerical_integration() {
    let beam = MultiSegmentBeam {
        segments: vec![
            segment(0, 900.0, 20.0),
            segment(1, 1500.0, 25.0),
            segment(2, 600.0, 15.0),
        ],
        joints: (0..2)
            .map(|i| JointConfig {
                left_segment_id: i,
                right_segment_id: i + 1,
                equilibrium_tolerance: 1e-6,
            })
            .collect(),
        distributed_load: 0.5,
    };
    let out = BeamSolver::new(1e-9).solve(&beam).unwrap();
    let m = [
        0.0,
        out.joint_states[0].M_left,
        out.joint_states[1].M_left,
        0.0,
    ];
    let ends: Vec<(f64, f64)> = (0..3)
        .map(|i| {
            let s = &beam.segments[i];
            integrate(s.length, s.EI(), 0.5, m[i], m[i + 1])
        })
        .collect();
    for k in 0..2 {
        let state = &out.joint_states[k];
        assert!((ends[k].1 - ends[k + 1].0).abs() < 1e-6);
        assert!((ends[k].1 - state.theta_left).abs() < 1e-6);
        assert!((ends[k + 1].0 - state.theta_right).abs() < 1e-6);
    }
}

#[test]
fn saved_things_come_back_whole() {
    let mut tile = FleetTile::new("r".into(), "q".into(), "a".into())
        .with_domain("d".into())
        .with_tags(vec!["t".into()]);
    tile.timestamp = 5.0;
    let back = glue_to_tile(&tile_to_glue(&tile)).unwrap();
    assert_eq!(
        (back.domain, back.tags, back.timestamp),
        (tile.domain, tile.tags, 5.0)
    );

    let g = graph(3, &[(0, 1), (1, 2), (2, 0)]);
    let text = serde_json::to_string(&g).unwrap();
    let back: FleetGraph = serde_json::from_str(&text).unwrap();
    assert!(back.check_laman_rigidity().is_minimally_rigid);
    assert!(serde_json::from_str::<FleetGraph>(&text.replace("[1,2]", "[1,9]")).is_err());
}
