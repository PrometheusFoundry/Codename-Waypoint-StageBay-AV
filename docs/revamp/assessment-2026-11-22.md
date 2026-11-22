# CablePath AV revamp: assessment and staged plan (2026-11-22)

Input: Mubeen's "Complete UI/UX revamp" spec and section 7A (dual measurement
systems), 2026-11-22. Baseline: `main` at 6c62697 (PRs #16 to #23 merged).
Everything below was checked in the repo unless marked otherwise.

## Stack (VERIFIED from manifests)

Rust 2024 workspace. UI: Leptos 0.8 compiled to WASM (`apps/desktop-ui`).
Shell: Tauri 2, Windows first (`apps/desktop-tauri`). Crates: `domain` (pure
engine, no dependencies), `cad` (DXF via the `dxf` crate), `app-dto`,
`app-core` (sessions, workspace), `project-store` (SQLite, migrations 1 to 5),
`pullsheet` (CSV), `inventory` (stock CSV), `export` (CSV, XLSX, PDF).
About 22 000 lines of Rust; about 340 tests before this work.

## 1. What already works (VERIFIED by tests; Windows run by the PC thread)

- Engine: integer-micrometre lengths, explained contributions, approved rules
  only, slack % with min/max (ADR-0003), stock selection and joins, findings,
  2^53 um cap, unresolved instead of guessed.
- DXF import (LINE, LWPOLYLINE, simple POLYLINE, INSERT, TEXT), read-only
  copy + SHA-256, `$INSUNITS` with exact factors, snap-point tracing along
  tray layers with shortest path.
- Project store: SQLite with migrations and transactions, staged pull-sheet
  import with a diff, append-only slack history, route ids never reused.
- Exports: CSV, XLSX, PDF to `<project>/exports/`, no overwrite.
- Dark CAD workspace (sidebar, canvas, inspector, takeoff table, Ctrl+K
  search, undo), feet-inches display by default.

## 2. What needs to improve

- Measurement (7A): parsing lived in the UI and was feet-inches only;
  formatting was split; no project measurement settings; display mode is a
  UI signal, not saved with the project. **Fixed in this PR for the engine.**
- Drawing scale: unknown `$INSUNITS` leaves every leg unresolved with no way
  to confirm units or calibrate. Arcs (bulge) are unresolved.
- Exports always print feet-inches + micrometres; no unit choice.
- Route model is "snap-id picks re-traced on open"; no free points, editing,
  split/merge, branches or shared segments.

## 3. What can be reused

The engine, store, migrations, pull-sheet staging/diff, exports and the
workspace shell. The revamp extends them; nothing needs a rewrite.

## 4. What needs to be implemented (spec sections)

PDF drawings (5), DWG via AutoCAD LT DXF export only (5), guided calibration
UI (5), free-point routes, editing, snapping options, shared segments (6),
cable library CRUD beyond the stock CSV (8), XLSX pull sheets and
reconciliation (9), bulk takeoff edits (10), full command palette and
configurable shortcuts (11), validation panel with fixes (12), autosave,
crash recovery, backups, archives (13), DXF annotation export and export
preview (14), virtualised tables (15).

## 5. Technical risks

- Real AutoCAD LT drawings: BLOCKED until Mubeen provides an authorised,
  sanitised sample. All DXF work uses synthetic files.
- PDF vector rendering in Rust/WASM offline: needs a licence and size review
  (pdfium is Apache-2.0 but a native binary; pdf.js is Apache-2.0 JS).
- Windows behaviour can only be checked on the PC (the "Build the real
  CablePath AV app" thread owns PC runs).
- Schema changes need migrations with backup and tests (rule 17).

## Staged plan (small stacked draft PRs)

1. **Measurement core** (this PR): `domain::measure` service, ADR-0004,
   consolidation of the UI parser and the feet-inches formatter, tests.
2. **Units in the project**: migration 6 for `MeasurementSettings` and a
   per-drawing `DrawingScale`; `cad` tracing through `DrawingScale`; unit
   confirmation on import when `$INSUNITS` is missing; settings screen;
   replace `UnitMode`.
3. **Calibration workflow**: two-point pick on the canvas, typed distance in
   any unit, scale shown, warning badge when uncalibrated, re-measure.
4. **Export units**: metric / imperial / project choice, unit columns.
5. Then the spec's stages 3 to 6 in order: routing model and editing,
   cable library, pull-sheet reconciliation, validation, persistence and
   recovery, exports, palette and shortcuts.
