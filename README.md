# fleet-coordinate


## Meta

**Domain:** constraint-theory
**Depends on:** holonomy-consensus
**Depended by:** fleet-spread, fleet-topology, fleet-homology, fleet-manifest, fleet-keel
**Implements:** laman-rigidity, h1-detection, trust-graph
**Related:** holonomy-consensus, constraint-theory-ecosystem


[![CI](https://github.com/SuperInstance/fleet-coordinate/actions/workflows/rust-ci.yml/badge.svg)](https://github.com/SuperInstance/fleet-coordinate/actions/workflows/rust-ci.yml)

**Checks on a small agent graph: is it rigid, do neighbours point the same way, and how many spare cycles does it have.**

---

## What This Crate Actually Does

You have N agents. Each has neighbors, and each holds a direction. `fleet-coordinate` answers a few plain questions about that:

1. **Rigidity** — Is the graph generically rigid in the plane, and is it a Laman graph (rigid with no spare edge, `E = 2V − 3`)? Decided by the (2,3) pebble game. It looks only at who is joined to whom, not at positions.
2. **Agreement** — For each agent, is the cosine between its direction and each neighbour's above a tolerance? An agent with no direction, or a neighbour without one, is *unknown*, never a pass.
3. **Cycle count** — `β₁ = E − V + C`, and whether there are more edges than `2V − 3`.
4. **Direction codes** — 48 unit vectors with rational coordinates (Pythagorean triples). A code is one byte; encoding snaps a vector to the nearest direction and drops its length.
5. **Continuous beam** — Support moments of a beam on simple supports under a uniform load, by the three-moment equation.

It sends no messages and runs no protocol. It does not compute holonomy, does not tolerate or detect dishonest agents, and says nothing about what agents intend. The module names `zhc` and `emergence` are older than this description.

## Install

```bash
cargo add fleet-coordinate
```

## Usage

```rust
use fleet_coordinate::{Config, FleetCoordinate};

let mut fleet = FleetCoordinate::new(Config::default());
for (id, x, y) in [(1, 0.0, 0.0), (2, 1.0, 0.0), (3, 0.5, 0.866)] {
    fleet.add_agent(id, [x, y], vec![]);
    fleet.set_state(id, [1.0, 0.0, 0.0]);
}
fleet.add_trust_edge(1, 2);
fleet.add_trust_edge(2, 3);
fleet.add_trust_edge(3, 1);

// 3 vertices, 3 edges: E = 2V − 3. A Laman graph.
let report = fleet.analyze();
assert!(report.rigidity.is_minimally_rigid);
assert!(report.fleet_theorem.all_checks_passed);
```

### Count cycles

```rust
use fleet_coordinate::EmergenceDetector;

let result = EmergenceDetector::detect(5, 8, 1).unwrap();
assert_eq!(result.h1, 4);
assert!(result.emergence_detected); // 8 edges > 2·5 − 3
```

### Encode a direction

```rust
use fleet_coordinate::TrustTopology;

let encoder = TrustTopology::new();
let code = encoder.encode(0.7, 0.3).unwrap();
let (x, y) = encoder.decode(code).unwrap(); // a unit vector near (0.92, 0.39)
assert!(x > y && y > 0.0);
```

## Architecture

```text
src/
├── lib.rs              Public API, re-exports
├── zhc.rs              Neighbour agreement check
├── beam.rs             Continuous beam, three-moment equation
├── pythagorean48.rs    48-direction table
├── graph.rs            Agent graph, rigidity
├── emergence.rs        Edge and cycle counts
├── tile.rs             PLATO tile records
└── integration.rs      FleetCoordinate, tying them together
```

## Related

- **[holonomy-consensus](https://github.com/SuperInstance/holonomy-consensus)**
- **[constraint-theory-core](https://github.com/SuperInstance/constraint-theory-core)**

## License

MIT
