# Handoff: LED wall persistence and Video & LED workspace (slice 5a and 5b)

- Owner: GIDEON thread "Integrate ledwalltool into StageBay" (served by Sonnet 5.5, not the Opus 5.5 pin; no named specialist agent was invoked)
- Date: 2026-12-20
- Branch: `claude/ledwall-5-workspace` (PR 139), based on main after slices 1 to 4 merged

## Scope
- 5a: the LED wall project lives in the shared project file (schema migration 16, one JSON document), validated on save by `ProjectWorkspace::set_led_project`; `led_project` on the workspace state DTO; Tauri command `ws_set_led_project`. `serde` feature on `cablepath-ledwall` and on `Length` (negative refused).
- 5b: `apps/desktop-ui/src/ledwall_ui.rs`, the Video & LED page. Left: walls and processors with add/delete forms. Centre: panel map coloured by data port (click toggles a panel). Right: planner totals and findings. Bottom tabs: data runs, power circuits, cables with stock lengths, label preview, parts list. Findings and parts are worded by the new `cablepath_ledwall::text` in FR/EN.

## Checks (Linux)
- VERIFIED: ledwall (incl. serde round trip), project-store, app-core (`led_project` test), desktop-ui 248 tests (4 new SSR tests, English catalog scan), clippy `-D warnings` and `fmt --check`, wasm32 `cargo check` of the UI with `--features tauri`.
- NOT RUN: the Tauri crate build (needs system GTK libs here), a real window check on Windows, any macOS build, Swift comparison.

## Decisions
- The store keeps the JSON text; the app layer owns validation, so project-store does not depend on the planner.
- The page edits the whole project and saves it in one call; the planner is re-run from the saved text.
- No inline `style=` (CSP test): layout is in `style.css`.

## Known gaps and next step
Not yet in the UI: Processor Map, Comp view, label designer and print, inspector for wall position/rigging/wiring, processor settings, equipment dragging, feeder size, disclaimer on first launch. Slice 5c adds the wall inspector and processor settings; slice 6 the exports (PDF/CSV/pixel maps), `.ledwall` import and demo sets.
