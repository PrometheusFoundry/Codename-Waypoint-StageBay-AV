# FORGE handoff: pull sheet and reconcile edge-case tests

- Owner: FORGE (Sonnet 5.5). Date: 2026-12-20.
- Scope: test coverage only. No file under any `src/` was edited.
- Files added: `crates/pullsheet/tests/edge_cases.rs` (47 tests),
  `crates/app-core/tests/reconcile_edge_cases.rs` (29 tests).
- Decisions: tests assert observed, hand-checked behaviour. The pull sheet
  adapter keeps length and quantity cells as raw text; `reconcile` has no
  length comparison or tolerance (only QUANTITY_*, CABLE_TYPE_MISMATCH,
  MISSING_ENDPOINT, DUPLICATE_RECORD, SHEET_ITEM_NO_ROUTE,
  ROUTE_NO_SHEET_REF, UNRESOLVED_ASSIGNMENT).
- Checks: `cargo test -p cablepath-pullsheet` all pass (47 new);
  `cargo test -p cablepath-app-core --test reconcile_edge_cases` 29 pass.
- Known issues: none found that fail. Observations (not bugs): type and
  duplicate keys do not fold accents; "+2" is read as quantity 2.
- Not run: workbook (.xlsx) and real PDF edge cases; full app-core suite;
  clippy; tauri/desktop-ui.
- Next step: GIDEON decides whether accent folding / length comparison
  belong in reconcile.
