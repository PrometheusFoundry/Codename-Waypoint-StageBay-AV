# Handoff: plan PNG export (slice 7 of cable IDs, routes and exports)

Owner: Claude (cloud session). Date: 2027-01-01.

## Scope
`cablepath_export::plan_png(svg, max_px)` draws the plan SVG to a PNG with `resvg` (offline, pure Rust),
white background, at most 2000 px on the long side. `ProjectWorkspace::export_plan_png`, command `ws_export_plan_png`.
Legend no longer prints empty separators.

## Dependency note (CLAUDE.md)
- Purpose: rasterize the SVG. Licence: resvg/usvg `Apache-2.0 OR MIT`, tiny-skia BSD-3-Clause. Offline: yes, no network code used.
- Maintenance cost: one more graphics crate family (about 20 new crates); removable by deleting `plan_png`.
- Correction: an earlier message called resvg MPL-2.0; its declared licence is Apache-2.0 OR MIT.
- Fonts: text uses system fonts (no bundled TTF; the bundled fonts are woff2, which this library cannot read).
  With no system fonts the lines are drawn and the text is left out. Pixels can differ between machines, so no byte-golden test.

## Checks
- `cargo test -p cablepath-export`, `-p cablepath-app-core --test route_types`: PASSED (VERIFIED, cloud). Output image looked at once (lines, tags, legend drawn).
- Windows fonts, very large drawing, Tauri build, clippy: NOT RUN.

## Remaining
Buttons in the UI for SVG/PNG/JSON, label editor, route type and ID pattern screens, slack column in CSV/PDF.

## Storage & Cleanup Report
NOT RUN for a measure. Disk was 29 GB free after the earlier prune; new crates add build output. Nothing removed this slice.
