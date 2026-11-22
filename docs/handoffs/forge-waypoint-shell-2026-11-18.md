# FORGE handoff: Waypoint shell and sections (contract B)

Owner: FORGE (Sonnet). Date: 2026-11-18. Branch: feat/waypoint-workspace.

## Scope
Dark design system, application shell, non-workspace sections.

## Files changed
apps/desktop-ui/style.css (full dark rewrite), src/shell.rs, src/sections.rs (new),
src/takeoff.rs (TakeoffTable, resizable dock, clamp_dock_height), src/inspector.rs
(aside -> section.inspector), src/icons.rs, src/lib.rs, tests/render.rs (adapted, +7 tests).

## Decisions
- AppView new optional props: ws, section (RwSignal<Section>), tools (tool-bar slot),
  object_panel (Callback<String, AnyView>). app.rs compiles unchanged.
- Default selection is None (cable list in context panel); initial_selected selects a route.
  Context panel back button (testid ctx-back) clears the selection.
- Drawings workspace stays mounted (hidden) when another section is active, so the canvas
  slot (AnyView) is never rebuilt. FORGE A: canvas may be display:none, size 0 while hidden.
- `project` prop ending in .dxf is treated as the drawing name (app.rs passes the drawing file there).
- Save chip always "Non enregistré · en mémoire" (no real save signal). Synthetic banner became a top-bar chip.
- KPI strip only on Dashboard. pill-units/zoom/coords moved to status bar; zoom/cursor show "—" without a drawing.
- Tauri toolbar AnyView is mounted once in a command strip (Drawings + Projects sections only).
- Units control has all 5 UnitMode values (metric + imperial) in workspace toolbar and Réglages.
- Big view! trees need .into_any() splits or rustc hits the query depth limit.

## Checks
cargo test -p cablepath-desktop-ui: all pass (55 render + units). clippy wasm demo, wasm tauri,
native all-targets -D warnings: clean. fmt --check: clean. grep style=": empty.
Browser: trace3.js (trace2 adapted: ctx-back + dashboard click) total 87.000 m, errors [].
Screenshots in scratchpad forgeb/sec-*.png. Dock drag verified 120..576 px.

## Known issues / not run
- Plan slot is 64.3% of 1600x960 (closed dock); PlanView's own bar/hint (plan.rs) eat more.
- Tauri build not run in the app; Tauri toolbar placement unseen visually.
- No pointer-drag unit test (browser-verified only).

## Next step
FORGE A: fill `tools` slot and canvas into plan; wire ws.cursor/zoom/selection; pass `ws` from app.rs.
