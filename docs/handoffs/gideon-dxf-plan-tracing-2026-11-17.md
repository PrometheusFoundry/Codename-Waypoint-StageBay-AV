# Handoff: DXF plan import and cable path tracing (GIDEON, cloud)

- **Owner:** GIDEON (cloud) · **Date:** 2026-11-17
- **Branch:** `feat/dxf-plan-tracing`, based on `feat/canvas-style` (PR #14)
- **Status:** PARTIALLY VERIFIED (core + browser demo; Tauri wiring not built)

## Ask and decision
Mubeen: "input the DWG inside the software to create cable paths, and a demo".
Decision card (Mubeen, 2026-11-17): **DXF from AutoCAD now, DWG spike next**
(ADR-0001 option D; ACadSharp spike follows). This also answers roadmap Q1 for now.

## What was built
- `crates/cad` (new, pure, no I/O): `parse_dxf(bytes)` → `Plan` (units, layers,
  model-space LINE/LWPOLYLINE/POLYLINE paths, INSERT equipment with TAG, TEXT,
  unsupported entities by handle, extents). `snap_points()`, `trace_route(plan, id,
  picks, route_layers)`, `plan_dto()`.
  - Tracing follows the **tray network** (paths on `route_layers`, joined where
    vertices coincide) by the shortest route (Dijkstra, deterministic ties); picks the
    network does not connect are a straight "ligne directe". Every leg's source text
    names the file, the snap ids and the path handles.
  - Lengths: exact integer µm-per-unit only for mm, cm, dm, m, in, ft, yd; distance in
    drawing units × factor, **rounded to the nearest µm** (the one rounding, stated in
    the code and the fixture notes). Unknown units (R12, `$INSUNITS` 0) → every leg
    Unresolved. A bulge (arc) on the followed path → Unresolved (not yet measured).
- `app-dto`: `PlanDto`, `PlanPathDto`, `PlanBlockDto`, `PlanTextDto`, `SnapDto`,
  `TracedPathDto` (display only, no lengths).
- UI: `plan::PlanView` (SVG plan, layer colours, equipment tags, snap points, tracing
  mode with remove-last/cancel/finish, traced routes in blue), `plan::PlanInventory`
  (layers + equipment replace the left-pane placeholders), AppView `plan`,
  `inventory`, `initial_selected` slots. Demo App: "Ouvrir le plan de démo".
- `plan_demo` (demo build only): the page runs `cablepath-cad` + the engine on the
  SYNTHETIC venue; traced routes use the synthetic catalog CAT-2026-01, no rules.
- Fixture: `fixtures/synthetic/dxf/synthetic-venue-mm-r2018.dxf` + `EXPECTED-venue.md`,
  generator `scripts/generate_synthetic_venue_dxf.py`.

## Dependencies
- `dxf =0.6.2` (MIT), already vetted in the Phase 0 spike; offline parser.
- `uuid` (MIT/Apache-2.0) with feature `js`, **demo build only**: the DXF crate uses
  uuid, which needs a randomness source on wasm. Not in the Tauri UI build.

## Checks
| Check | Result |
|---|---|
| `cargo test -p cablepath-cad` | VERIFIED, 11 pass (hand-calculated: 40 000, 40 000, 7 000 mm, 1 414 214 µm) |
| `cargo test -p cablepath-desktop-ui --features demo` | VERIFIED, 47 pass (3 new) |
| workspace tests, clippy `-D warnings` (workspace, UI demo, UI tauri wasm32), fmt | VERIFIED |
| Browser demo (Chromium): open plan, trace RACK-01→SPK-L, →SPK-R, →PJ-01 | VERIFIED: 3 resolved, total 87.000 m, no console errors |
| Real DWG/DXF from a venue | BLOCKED (B1: authorised sample) |
| Tauri window | NOT RUN, not wired |

## Known issues / not built
- The tracing preview is a dashed line between clicks; the final route follows trays.
- Route layers are fixed to `AV-TRAY` in the demo; a per-project layer mapping (M2.5) is needed.
- Arcs (bulges) on trays, block transforms, paper space, xrefs, DWG: not measured.
- Traced routes are not saved to the project store yet; the selected route is not
  highlighted on the plan.

## Exact next step
Tauri: commands `import_dxf(path)` (registers the source via M1.3, returns `PlanDto`)
and `trace_route(picks)` (saves the route, returns the snapshot); then run it on the PC
with a DXF exported from AutoCAD LT.
