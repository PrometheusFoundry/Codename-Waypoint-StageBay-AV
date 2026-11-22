# Handoff: units in the exports (revamp stage 5)

- Owner: GIDEON (cloud session)
- Date: 2026-11-22
- Status: VERIFIED in the cloud (tests, clippy, real Tauri window on Linux). Windows NOT RUN.
- Objective: spec 7A, exports use the project's length format and say so.

## Verified accomplishments
- `ExportMeta.length_format` (the project's display format, from
  `MeasurementSettings::display()` in `ProjectWorkspace::export`).
- CSV, XLSX (all sheets) and PDF write display lengths through
  `measure::format_length(..).text`; column headers name the unit
  (`Parcours mesuré (mm)`, `Requise (ft-in)`...). Exact µm columns unchanged.
- XLSX Info sheet and the PDF summary carry a "Longueurs" line with unit,
  precision and rounding (`LengthFormat::summary_fr`), e.g.
  "ft-in au 1/16 po, arrondi supérieur (jamais plus court) ; valeurs exactes en µm".
- Domain: `LengthFormat::unit_label`, `LengthFormat::summary_fr`.
- Default (imperial ft-in 1/16 up) export bytes are unchanged except the new
  Info/summary line; existing golden tests pass untouched.

## Decisions
- No per-cell rounding marker in exports (cells stay clean for spreadsheets);
  the rounding is stated once in the format line and the exact µm sit beside.

## Files changed
crates/domain/src/measure.rs; crates/export/src/{lib,csv,xlsx,pdf}.rs;
crates/export/tests/export.rs (+1); crates/app-core/src/workspace.rs;
crates/app-core/tests/measurement_flow.rs (+1).

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: VERIFIED, 397 passed, 0 failed.
- clippy `-D warnings`, fmt: VERIFIED clean.
- Real Tauri window E2E: project set to metric mm, CSV exported from
  Rapports; header "Parcours mesuré (mm)…(µm)", row "6096 mm,…,6096000".
- Windows: NOT RUN.

## Model / agent usage
GIDEON only.

## Next actions
Spec §6 routing model and §8 cable library (stage 6), then pull-sheet
reconciliation, validation, persistence/recovery, palette.
