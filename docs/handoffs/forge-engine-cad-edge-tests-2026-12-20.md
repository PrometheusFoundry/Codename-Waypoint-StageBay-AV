# Handoff: FORGE, engine and CAD edge-case tests (2026-12-20)

- Owner: FORGE. Date: 2026-12-20. Branch: claude/project-thread-pdhcn5.
- Scope: test coverage only for `crates/domain/src/lib.rs` (calculate, summarize, slack, join, stock, 2^53 cap) and `crates/cad/src/lib.rs` (DXF units, snapping, trace, arcs). `measure.rs` untouched.

## Files changed (new only; no `src/` edits, no commit)
- `crates/domain/tests/engine_edge_cases.rs` (64 tests)
- `crates/cad/tests/trace_edge_cases.rs` (41 tests)

## Checks
- `cargo test -p cablepath-domain`: all suites pass (engine_edge_cases 64 passed, 0 ignored). VERIFIED.
- `cargo test -p cablepath-cad`: all suites pass (trace_edge_cases 41 passed, 0 ignored). VERIFIED.
- Tauri / desktop-ui, clippy, fmt: NOT RUN.

## Suspected bugs
None found that fail a test. Observations (not asserted as defects):
- `crates/cad/src/lib.rs:608-654`: segment ids use the window index, so a coincident first pick yields `L2` with no `L1` (ids skip). Tests only assert count and length.
- `crates/cad/src/lib.rs:200`: `$INSUNITS` 7 (km) and 3 (miles) give `Unknown` scale (no `um_per_unit` arm for km although `LinearUnit::Kilometre` exists). Safe (unresolved) but possibly a gap.

## Known issues / remaining work
- DWG ingest path (`dwg.rs`), `annotate_dxf`, `plan_dto` edge cases not covered here.
- Next step: GIDEON reviews the two test files, then commits.
