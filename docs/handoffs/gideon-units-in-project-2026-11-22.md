# GIDEON handoff: units saved with the project, revamp stage 2 (2026-11-22)

- **Task ID:** REV-02 (revamp spec 7A sections 2 to 4)
- **Owner:** GIDEON (lead orchestrator, cloud session)
- **Date:** 2026-11-22
- **Branch / PR:** `claude/project-thread-e5eyjq` (restarted from main after
  PR #24 merged), new draft PR, base `main`
- **Status:** PARTIALLY VERIFIED (cloud tests, clippy, WASM check VERIFIED;
  Windows and the real window NOT RUN)

## Objective
Save the measurement settings and each drawing's scale in the project, never
assume a drawing's unit, and let the operator confirm or correct it.

## Verified accomplishments
- Migration 6 (`crates/project-store`): `measurement_settings` (one row,
  imperial defaults for existing projects), `drawing_scales` (confirmed unit
  or calibration per registered drawing), `drawing_scale_history`
  (append-only, triggers). Existing v5 projects migrate after the existing
  automatic backup (`project.sqlite.v5.bak`); tested.
- `cablepath-cad`: `Plan.scale` (`DrawingScale`); tracing measures only
  through it. `header_scale()` builds the file-header scale. `PlanDto` adds
  `scale_kind` and `scale_um_per_unit`.
- Domain: stable persistence codes (`Code` trait), `Decimetre` unit,
  `LinearUnit::from_um_per_unit`, settings validation.
- `app-core` `ProjectWorkspace`: `confirm_drawing_units`,
  `calibrate_drawing` (any unit; bare number = project input unit),
  `clear_drawing_scale`, `set_measurement`. Each saves first, then re-measures
  every route from its picks. Scale is re-applied on open and on re-import of
  the same file.
- Tauri: `ws_confirm_drawing_units`, `ws_calibrate_drawing`,
  `ws_clear_drawing_scale`, `ws_set_measurement`.
- UI: Drawing panel shows a red "Dessin non étalonné" prompt with a unit
  choice when the scale is unknown, a "unit is wrong?" correction otherwise,
  and "Revenir à l'en-tête" when a person set the scale. Réglages gets a
  "Mesures du projet" card (system, styles, fraction, decimals, rounding,
  notation, bare-number unit) with a live preview through the shared
  formatter. The view's unit mode follows the project system when it changes.

## Files changed
crates/domain (measure.rs, lib.rs, tests/measure.rs), crates/cad (lib.rs,
tests/venue.rs), crates/project-store (lib.rs, measurement.rs new,
tests/measurement.rs new), crates/app-dto (lib.rs), crates/app-core
(plan.rs, workspace.rs, tests/measurement_flow.rs new), apps/desktop-tauri
(lib.rs), apps/desktop-ui (api.rs, app.rs, project_ui.rs, sections.rs,
workspace.rs, tests/measurement_ui.rs new), this handoff.

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: VERIFIED,
  388 passed, 0 failed (+22 since stage 1).
- `cargo clippy --workspace --exclude cablepath-desktop-tauri --all-targets
  -D warnings`: VERIFIED clean. `cargo fmt --check`: clean.
- `cargo clippy -p cablepath-desktop-tauri --all-targets -D warnings` and its
  tests: VERIFIED after installing GTK/WebKit dev packages in the container,
  with a throwaway placeholder `apps/desktop-ui/dist` (not committed).
- `cargo check -p cablepath-desktop-ui --target wasm32-unknown-unknown`:
  VERIFIED clean. `trunk build`: NOT RUN.
- Real Tauri window / screenshots: NOT RUN. Windows: NOT RUN (PC thread).

## Decisions
- A file-header scale is never stored as a person's choice; "no row" means
  header or unknown. Clearing a scale is recorded in the history.
- Settings are display/entry only; changing them re-traces nothing.
- UnitMode (view menu) is kept for now and follows the project system; full
  replacement by the project's format (precision, rounding) is next.

## Model / agent usage
GIDEON only. No subagent, NVIDIA or skill invocation. Obsidian/Graphify
BLOCKED from the cloud.

## Outstanding work / next actions
1. Stage 3: calibration tool on the canvas (two picks + typed distance →
   `ws_calibrate_drawing`, already implemented and tested in the core).
2. Replace UnitMode with the project's `LengthFormat` across the UI.
3. Stage 4: export unit choice.
