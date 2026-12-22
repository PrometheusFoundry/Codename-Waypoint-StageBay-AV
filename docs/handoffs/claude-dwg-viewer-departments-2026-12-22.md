# Handoff: DWG viewer and department cable paths

Owner: Claude (cloud session, project thread). Date: 2026-12-22.

## Scope
Whole-drawing canvas viewer in the Plan pane; per-department cable paths
(ADR-0012) through store, core, UI, exports and annotated DXF.

## Files changed
New: `crates/view/*`, `apps/desktop-ui/viewer.js`, `src/plan_view.rs`,
`src/department_ui.rs`, `crates/project-store/src/cable_departments.rs`,
`crates/app-core/tests/departments.rs`, ADR-0012. Modified: store migration 26,
app-core plan/workspace/grouping, app-dto, export (csv/xlsx/pdf), cad
annotations, Tauri commands (`ws_plan_view`, `ws_set_department_*`,
`ws_add_department`, `ws_trace` department), UI plan/takeoff/workspace/app.

## Checks
- VERIFIED: `cargo test --workspace --no-fail-fast`: 1292 passed, 0 failed;
  `cargo clippy --workspace --all-targets -D warnings` clean; `cargo fmt --check`
  clean; wasm check (`--features tauri`) clean.
- VERIFIED (cloud, real client DWG, not committed): view build about 35 s,
  361,669 strokes, 372 layers; Chromium harness draws fit in about 25 ms.
- NOT RUN: the viewer inside the real Tauri window, the real DWG on his PC,
  a real-DWG trace in the app, Windows/macOS, a JS unit test, UI render tests
  for the department panel.

## Known issues
3D meshes/surfaces/hatch fills are not drawn (reported). Department panel only
shows with a saved project open. Migration 26 may collide with PR #179.
Dependencies: none new (acadrust already used; viewer.js has no deps).
Skills used: none invoked; verification run by hand.

## Next step
Install the PR build on the PC, open the 85 MB OneYoung DWG, check fit/pan/zoom,
trace one cable per department, and export CSV.
