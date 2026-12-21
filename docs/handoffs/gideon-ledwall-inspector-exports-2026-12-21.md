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

## Slice 6b: `.ledwall` import
- `cablepath_ledwall::import` (feature `import`): reads ledwalltool 1.3 Swift-Codable JSON, range-checks every number, converts to integer units (mm to um, kg to grams, metres to um, degrees to mdeg, Hz to mHz), maps UUIDs to small ids in file order, resolves processor models through the catalog or an embedded profile. Skipped sections (`drawing`, `room`, `processorProfiles`, `labelLogo`, label templates, `settings.powerBasis` typical, second screen colour, old split format) are returned in `ImportReport::skipped`, unknown models in `unknown_models`, bad typed lengths in `bad_overrides`.
- `ProjectWorkspace::import_ledwall(path, replace)`: `.ledwall` only, 32 MiB cap, refuses over existing LED data unless `replace`, keeps a checksummed copy of the original in the project, notes shown in the page. Tauri `ws_import_ledwall`; the page has an import card.
- VERIFIED: all five upstream samples import and their panel and pixel totals (and weight lower bound) equal values computed from the JSON itself; app-core import/replace/refusal test; 530 tests across ledwall, app-core, project-store, domain; 271 UI tests; clippy, fmt, wasm check.
- NOT RUN: files from other ledwalltool versions than 1.3, a Windows file dialog (the page takes a typed path like other imports), comparing results with the Swift app (needs a Mac).
- Honest limit: this is an adapter of what the planner models. Data not listed above was converted; it is not a byte-for-byte round trip, and nothing is written back to `.ledwall`.
