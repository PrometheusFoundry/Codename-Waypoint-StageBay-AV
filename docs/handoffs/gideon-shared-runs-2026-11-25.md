# Handoff: shared runs (revamp stage 6c)

- Owner: GIDEON (cloud session)
- Date: 2026-11-25
- Status: VERIFIED in the cloud (tests, clippy, wasm32, real Tauri window on Linux). Windows NOT RUN.
- Objective: spec §6 "Shared segments": several cables travel one physical path (FOH to a stage position) before branching; the path is stored once and lengths stay correct.

## Verified accomplishments
- Model: a **shared run** (`PC-nn`) is a pick list saved once. A cable uses it through a pick `s:PC-nn` (or `s:PC-nn:r`, walked backwards). Before tracing, `app_dto::picks::expand_runs` replaces the token with the run's picks, so every cable is measured over its whole physical path. Nothing is double-counted: each cable's length includes the run once, and the run's own length is shown once.
- Migration 7 (with the existing backup-before-migrate): `shared_runs`, `shared_run_picks` (CHECK: a run never holds a run; run id has no `:`), `workspace.next_run_number` (high-water mark, ids never reused). Routes keep using `traced_picks`. A v6 project migrates with its routes unchanged (test).
- Core (`PlanSession` / `ProjectWorkspace`):
  - `create_run_from_route(route, upto, name)`: the route's picks `0..=upto` become the run, and the route becomes `[s:PC-nn, …rest]` with the same geometry and length.
  - `edit_run`: re-traces every cable on the run. All or nothing: a run or a cable that no longer traces refuses the edit.
  - `rename_run`.
  - `remove_run`: cables get the run's points inline, with the same lengths. Refused while an unrestored route uses the run.
  - An unknown run in a route is an error. Nothing is guessed.
- `PlanStateDto.shared_runs` (`SharedRunDto`: points, `measured_um` or None when unresolved, `used_by`). Tauri commands: `ws_create_run`, `ws_edit_run`, `ws_rename_run`, `ws_remove_run`.
- UI:
  - Runs are drawn once as a wide translucent band under the cables.
  - A "Parcours communs" bar lists each run's id, name, length and cables, with Modifier and Supprimer (inline confirmation).
  - Route details: "Partager le début du tracé…" (choose the end point and a name), or the run the cable uses.
  - The Parcours tool has an "insert a shared run" select. It is inserted at the cursor, walked from the end nearest the previous point. A run pick has a dashed handle; it can't be dragged, only removed.
  - Editing a run uses the same handles as route editing, with its own banner.

## Decisions
- Shared runs are references, not copies, so one edit updates every cable. Per-cable length is still the whole path (each cable is a separate physical cable).
- The rename backend exists. There's no rename button yet: the name is set at creation.
- `RouteSummary` is unchanged. The run usage is in `SharedRunDto.used_by`. Exports don't list runs yet.

## Files changed
crates/app-dto/src/{lib,picks}.rs, crates/project-store/src/{lib,workspace}.rs, crates/project-store/tests/{measurement,workspace}.rs, crates/app-core/src/{plan,workspace}.rs, crates/app-core/tests/shared_runs.rs (new), apps/desktop-tauri/src-tauri/src/lib.rs, apps/desktop-ui/src/{api,app,details,pick_edit,plan,project_ui,workspace,workspace_state}.rs, style.css, tests/{pick_edit,render,workspace_ui}.rs.

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: VERIFIED, 419 passed, 0 failed (+7 tests):
  - expand and reverse;
  - store round trip, plus the v6 to v7 migration;
  - app-core share, branch, reverse, edit (all cables re-measured), bad edits refused, reopen, remove keeps lengths, ids not reused, rename;
  - UI helpers, render, bar and details.
- clippy `-D warnings`, fmt, wasm32 clippy (`--features tauri`): VERIFIED clean.
- Real Tauri window (scratch synthetic arc DXF, not committed):
  - C-001 `21' 3 15/16"↑`; shared up to point 2 as PC-01 `13' 1 1/2"↑`, and C-001 was unchanged.
  - C-002 = PC-01 + branch `16' 4 7/8"↑`; the bar showed "2 câble(s) : C-001, C-002".
  - Run end dragged: the run became `17' 4 15/16"↑` and C-002 `22' 9 5/8"↑`. C-001 was unchanged because its next leg is collinear.
  - Reopen restored the same values; removing the run kept both lengths; no alerts.
  - Screenshots: project files `cablepath/e2e-2026-11-25-shared-runs/`.
- Windows: NOT RUN.

## Next actions
Cable library (§8), then pull-sheet reconciliation, validation, persistence/recovery, palette. Optional: rename button, list shared runs in exports.
