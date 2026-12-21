# Handoff: wall inspector, processor settings and CSV exports (slices 5c and 6a)

- Owner: GIDEON thread "Integrate ledwalltool into StageBay" (Sonnet 5.5, not the Opus 5.5 pin; no named specialist agent invoked)
- Date: 2026-12-21
- Branch: `claude/ledwall-6-inspector`, based on main after PR 148

## Scope
- 5c: right-hand inspector (wall name, processor, data and power wiring pattern, canvas position, flown) and per-processor settings (input size, distros, backup, fiber) in the Video & LED page.
- 6a: `cablepath_ledwall::csv` (`cables_csv`, `bom_csv`), `ProjectWorkspace::export_led` (cables, parts, labels CSV into `<project>/exports/`), Tauri command `ws_export_led`, export buttons on the Cables, Labels and Parts tabs. `text::category_name` words the parts categories.

## Checks (Linux)
- VERIFIED: ledwall tests (slice4 now 12), app-core `led_project` tests (incl. export), desktop-ui 271 tests, clippy `-D warnings`, fmt, wasm32 `cargo check`.
- NOT RUN: Tauri crate build here, real window, macOS/Windows, opening the CSV in Excel.

## Decisions
- Unknown cable lengths are left empty in the CSV, never filled; a source column says estimated or typed.
- The CSV language follows the project's export language (FR default).

## Remaining
PDF drawing set and pixel maps, comp/mask images, `.ledwall` read-only import, demo sets, processor map and comp views, label designer and sheet PDF, wall geometry editing (position, hinge angles, rigging).
