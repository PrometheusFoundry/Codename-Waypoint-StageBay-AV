# FORGE handoff: Waypoint drawing workspace (contract A)

Owner: FORGE (Sonnet). Date: 2026-11-18. Branch: feat/waypoint-workspace.

## Scope
Toolbar, pan/zoom canvas, selection, route state styling, legend, context-panel components, wiring.

## Files changed
apps/desktop-ui: src/plan.rs (PlanView rewritten, PlanInventory removed, `unresolved_ids`),
src/canvas.rs (new, pure view geometry), src/workspace.rs (new: WorkspaceTools, ObjectPanel,
DrawingInfo, set_tool, toggle_layer), src/app.rs (demo + tauri wiring), src/icons.rs, src/lib.rs,
style.css (appended `/* Workspace canvas */`; removed superseded plan-view/snap/traced rules; `.legend`
of the donut untouched, canvas legend is `.canvas-legend`), tests/render.rs (adapted + 7 new),
tests/canvas.rs (new, hand-calculated). Not touched: shell.rs, sections.rs, crates, Tauri backend.

## Decisions
- Pan/zoom = SVG viewBox only. `vb: RwSignal<Option<[f64;4]>>` (None = fit) is created in app.rs and
  shared by PlanView and WorkspaceTools, so zoom/fit buttons need no command channel and the view
  survives the Tauri AppView rebuild after each trace. workspace_state.rs unchanged.
- Cursor mapping is pure math (canvas::screen_to_user, y-flip undone), not getScreenCTM; wheel zoom
  keeps the point under the cursor fixed (browser-verified identical X,Y before/after).
- getBoundingClientRect needs web-sys `DomRect` (not enabled). A 4-method wasm-bindgen extern in
  plan.rs `dom` (via leptos::wasm_bindgen) avoids adding a dependency or touching Cargo.toml.
- PlanView lost props `tracing`, `route_layers`, `on_finish`; gained `ws`, `vb`, `unresolved`.
  Finish moved to the toolbar (WorkspaceTools.on_finish). After finish: tool -> Select, new route selected.
- ObjectPanel/DrawingInfo take `ws` (+ `picks` for ObjectPanel) beyond the contract signature; they need
  them for the "Tracer depuis cet équipement" button and the toggles. DrawingInfo has optional route_layers.
- Vertex snaps are visible only with the Route tool; equipment rects and dots are clickable in Select and Route.
- Effects and window listeners are wasm-only (SSR tests have no executor).
- Esc: closes layers popover, else cancels routing, else clears selection. Shortcuts ignored in text
  fields (checkbox/radio focus does not count), with Ctrl/Meta/Alt, or outside Section::Drawings.
- Measure and Annotation: disabled, title "Concept · non construit".

## Checks (all PASS)
cargo test -p cablepath-desktop-ui: 60 render + 4 canvas + 4 units. clippy wasm demo, wasm tauri,
native all-targets -D warnings: clean. fmt --check clean. grep 'style="' src/*.rs: empty.
Browser (scratchpad trace4.js): 3 routes traced with Route tool, canvas select, object select, wheel
zoom (point fixed), pan, fit, key shortcuts, layer hide; total 87.000 m, errors [].
Screenshots: scratchpad/forgea/ (1-opened, 2-routing, 3-route-selected, 4-object-selected, 5-zoom-layer-hidden).

## Known issues / not run
- Canvas is 1208x817 = 64.3% of 1600x960 (71.5% of the main area). Closed dock handle (36 px) plus
  fixed 340 px context panel cap it below 65% of the full window; needs a shell change (dock handle
  height or context width). With a route selected the shell's RouteStrip takes ~30 px more.
- Tauri build not run in the app; Tauri toolbar placement unseen. Toolbar crowds at 1208 px while
  routing (search shrinks, status text ellipsises).
- No pointer-drag unit test (browser-verified only). Space+drag and middle-drag not browser-run.
- Texts (plan-text) have no layer in PlanTextDto, so they are never hidden.

## Next step
GIDEON: decide the 65% question (shell dock handle / context width), then review and push.
