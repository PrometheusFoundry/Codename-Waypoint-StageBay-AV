# Handoff: plan SVG export (slice 6 of cable IDs, routes and exports)

Owner: Claude (cloud session). Date: 2027-01-01.

## Scope
`cablepath_export::plan_svg` and `ProjectWorkspace::export_plan_svg` (command `ws_export_plan_svg`):
the open drawing's linework, equipment tags and every traced route (one colour each, dashed and "?"
when unresolved), with a legend (cable, from, to, department, route type, required length in the
display format). Lengths are the takeoff's. Text is escaped; no absolute paths; never overwrites.
Drawing coordinates are display only.

## Checks
- `cargo test -p cablepath-export`, `--test route_types` (app-core): PASSED (VERIFIED, cloud, synthetic drawing).
- Tauri build, clippy, Windows run, a large real drawing (85 MB DWG): NOT RUN. A huge drawing could make a very
  large SVG; no size cap yet.

## Remaining
PNG (needs a rasterizer crate: licence, offline behaviour, maintenance; PNG stays BLOCKED until chosen),
export button in the UI, SVG for a closed drawing.

## Storage & Cleanup Report
NOT RUN for a before/after measure this slice; disk was 29 GB free after the earlier prune. Nothing removed this slice.
