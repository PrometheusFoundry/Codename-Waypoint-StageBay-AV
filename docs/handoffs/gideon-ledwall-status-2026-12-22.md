# Handoff: LED wall module status (2026-12-22)

- Owner: GIDEON thread "Integrate ledwalltool into StageBay" (served by Sonnet 5.5, not the Opus 5.5 pin). No named subagents invoked.
- Scope: slices after PR 155. Merged: PR 155 (inspector, CSV exports, .ledwall import), PR 164 (Processors tab), PR 167 (processor names, planning-only note), PR 169 (label template picker and SVG preview via `ledwall::label_svg`).
- Checks (Linux, VERIFIED): ledwall, app-core, desktop-ui tests; clippy -D warnings; fmt; wasm32 check. NOT RUN: real Windows window, macOS/Windows CI, sheet printing, comparison with the Swift app.
- Decisions: merge main into branches for conflicts (no rebase); i18n conflicts resolved by keeping both sides then running the scan test.

## Remaining (parity matrix rows still PLANNED)
PDF drawing set and pixel maps (27); comp mask/template images (21); 4 demo sets (29); wall geometry editing, equipment dragging, feeder size, tag drawing (15, 17, 22); custom panels and processor profiles (2, 4); label element editing and sheet PDF (25); 3D view (30); cross-module links to takeoff and signal flow.

## Exact next step
Pixel map SVG per wall in `crates/ledwall` (pure, like `label_svg`), then export plumbing through app-core `export_led` and the Tauri command, avoiding style.css and shell layout files.
