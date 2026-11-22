# Handoff: show the measured path before the cable type is chosen

- Owner: GIDEON (cloud session)
- Date: 2026-11-22
- Status: VERIFIED in the cloud (tests, clippy, wasm32, real Tauri window on Linux). Windows NOT RUN.
- Objective: after calibration the operator sees the measured route length
  even while the total is unresolved (no cable type → no stock catalog).

## Verified accomplishments
- `components::measured_shown(result)`: the core's `measured_path_um` when
  every segment was measured (no unresolved segments). Pure geometry from
  the drawing scale; never the required length, never a guess.
- `RouteBadge` gains `resolved`; the canvas badge shows the measured path
  with an amber "parcours · total NON RÉSOLU" line while unresolved.
- Takeoff "Longueur mesurée", route details "Parcours mesuré" and the
  inspector use `measured_shown`; total, stock and the resolved count still
  use `shows_resolved` (unchanged).

## Files changed
apps/desktop-ui: src/components.rs, src/plan.rs, src/details.rs,
src/takeoff.rs, src/inspector.rs, style.css; tests/render.rs (+1 test,
badge test extended).

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: VERIFIED, 395 passed, 0 failed.
- clippy `-D warnings`, fmt, wasm32 check: VERIFIED clean.
- Real Tauri window E2E (synthetic unitless DXF calibrated to 20 ft, no
  cable type): badge `20' 0"` + "parcours · total NON RÉSOLU"; details
  measured `20' 0"`, total NON RÉSOLU; takeoff row measured `20' 0"`, total
  NON RÉSOLU.
- Windows: NOT RUN.

## Model / agent usage
GIDEON only.

## Next actions
Stage 5: export units (CSV/XLSX/PDF in the project format plus an exact µm column).
