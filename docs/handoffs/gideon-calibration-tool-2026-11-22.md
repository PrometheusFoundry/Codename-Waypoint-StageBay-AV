# GIDEON handoff: calibration tool on the canvas, revamp stage 3 (2026-11-22)

- **Task ID:** REV-03 (revamp spec §5 "Calibration", 7A §4)
- **Owner:** GIDEON (lead orchestrator, cloud session)
- **Date:** 2026-11-22
- **Branch / PR:** `claude/project-thread-e5eyjq` (restarted from main after
  PR #25 merged), new draft PR, base `main`
- **Status:** see Verification

## Objective
Give the operator the guided calibration workflow: pick two known points,
type the real distance in any unit, see the resulting scale, confirm.

## Accomplishments
- `Tool::Calibrate` (key **E**, toolbar "Étalonner"). Clicks snap to drawing
  snap points (path vertices and equipment), never a free screen position.
  The two picks draw a dashed amber segment.
- `CalibrateBar`: pick status, distance field (any unit; bare number = the
  project's input unit), live preview through the shared measurement
  service ("240.000 unités = 20' 0" (6096.000 mm) · 1 unité = 25.4000 mm =
  1.00000 in"), Apply (Enter) and Cancel (Escape). Apply calls
  `ws_calibrate_drawing` (stage 2); the core recomputes, saves, re-measures.
- Without a saved project the button is disabled and says why.
- Canvas banner "Dessin non étalonné" whenever the scale is unknown.
- Scale bar uses `scale_um_per_unit`, so it also works on calibrated and
  user-confirmed drawings.

## Files changed
apps/desktop-ui: workspace_state.rs (Tool::Calibrate, calib picks),
plan.rs (calibrate picks, marks, banner, scale bar), workspace.rs
(CalibrateCtl, calibration_preview, CalibrateBar, button, shortcuts),
app.rs (wiring), style.css; tests/measurement_ui.rs (+4 tests); this handoff.

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: VERIFIED,
  392 passed, 0 failed.
- `cargo clippy --workspace --all-targets -D warnings` and `cargo fmt`:
  VERIFIED clean. `cargo check --target wasm32-unknown-unknown` (UI):
  VERIFIED clean.
- Real Tauri window E2E (Linux cloud, Xvfb + tauri-driver + WebKitWebDriver,
  synthetic unitless DXF): VERIFIED. Unit prompt shown; confirming mm clears
  the unit alerts (route still unresolved: no cable type); calibrating two points as "20 ft" gives
  "5.000 unités = 20' 0\" (6096.000 mm)" and the drawing label switches to
  "étalonné : 5.000 unités = 20 ft"; settings preview shows
  24.6 m → 80' 8 9/16"↑. Layout fixes after the first run: settings form
  grid, preview as a chip under the input, banner moved top-left.
- Windows: NOT RUN (PC thread).

## Model / agent usage
GIDEON only. No subagent, NVIDIA or skill invocation.

## Next actions
1. Replace the view `UnitMode` with the project's `LengthFormat` everywhere
   (badges, takeoff, inspector) so precision and rounding settings apply.
2. Export unit choice (metric / imperial / project) with unit columns.
3. Then routing model work (spec §6).
