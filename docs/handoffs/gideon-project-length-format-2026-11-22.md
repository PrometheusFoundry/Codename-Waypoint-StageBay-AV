# Handoff: project length format everywhere (revamp stage 4)

- Owner: GIDEON (cloud session)
- Date: 2026-11-22
- Status: VERIFIED in the cloud (tests, clippy, wasm32, real Tauri window on Linux). Windows NOT RUN.
- Objective: spec 7A, project precision/rounding/style settings apply to every displayed length.

## Verified accomplishments
- `format::UnitMode` is now `{ view: UnitView, settings: MeasurementSettings }`.
  The view (Vue menu) only picks which systems to show; the project's
  `LengthFormat` per system decides style, precision and rounding, through
  the one measurement service (`measure::format_length(..).marked()`).
- Associated consts `UnitMode::FeetInches`, `Metres`, ... keep existing
  callers working with the default settings.
- The app syncs `ws.units.settings` from every workspace state; a change of
  system switches the view to the project's primary system.
- Labels follow the styles (e.g. `mm`, `ft + mm`). The scale bar uses the
  compact form of the current mode.
- Settings card: choosing a metric style sets a sensible precision
  (mm 0, cm 1, m/km 3).

## Files changed
apps/desktop-ui: src/format.rs, src/sections.rs, src/plan.rs, src/app.rs,
src/project_ui.rs; tests/units.rs (+2 tests), tests/render.rs (Both view now
shows the project's metric format with its rounding marker beside the exact µm).

## Decisions
- The metric view no longer prints six decimals for non-mm values: it uses the
  project format (default metres to the mm, rounded up, marked ↑). The exact
  integer stays available in the µm and "m + µm" views. Display only.

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: VERIFIED, 394 passed, 0 failed.
- `cargo clippy --workspace --all-targets -D warnings`, `cargo fmt`, wasm32 check: VERIFIED clean.
- Real Tauri window E2E (Xvfb + tauri-driver, synthetic unitless DXF): VERIFIED.
  Imperial scale bar `2' 0"`, pill `Unités : ft-in`; after saving system
  metric + style mm, scale bar `1000 mm`, pill `Unités : mm`, preview
  `24.6 m → 24600 mm`.
- Windows: NOT RUN.

## Model / agent usage
GIDEON only.

## Known issues / next actions
1. Measured route length is hidden while the cable type is unset
   (`shows_resolved` gating): after calibrating, the operator still sees
   NON RÉSOLU. Show the measured path length separately from the stock result.
2. Stage 5: export units (CSV/XLSX/PDF use the project format + exact µm column).
