# Changelog

## 0.2.0

Breaking.

- Rigidity is decided by the pebble game; it was an edge count with a 5% margin, so K5 was "not rigid" and some flexible graphs "rigid".
- Joining two agents no longer erases their states. Agents have no state until `set_state`; a missing state is reported as unknown.
- `analyze` no longer panics with fewer than two agents, and no longer reports fixed answers (`drift_free` and similar are removed).
- The direction table had 44 distinct entries of 48; entries 44 to 47 are now (±20/29, ±21/29).
- The beam solver solves the continuous beam; it returned per-span constants. Unsupported boundary conditions are an error.
- Cycle count is correct for graphs in several parts. Impossible counts give `None`. The made-up `confidence` is removed.
- Saved graphs are checked when loaded; tiles keep domain, tags and time through `tile_to_glue`.
- Unused dependencies removed.
- README rewritten: the timing, voting, Byzantine and drift claims had nothing behind them.
