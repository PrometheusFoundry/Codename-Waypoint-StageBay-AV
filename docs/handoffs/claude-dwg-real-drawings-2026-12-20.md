# Handoff: real-drawing DWG test and ARC measuring (Claude thread, 2026-12-20)

Owner: Claude (thread session). Scope: ADR-0008 first test on two authorised real AutoCAD DWGs (client data, never in git; only aggregate counts are recorded here), plus the smallest fix for what it showed.

## Results (VERIFIED, Linux release build, main 760487d)
- Both files are AC1032, open and convert with `cad::dwg`. No error, no panic.
- Header units: INSUNITS 1 (inch) in both, so the scale starts as inches from the file header. Calibration NOT RUN.
- File A (11 MB): 315 layers, convert 2.5 s + parse 1.1 s. File B (85 MB): 372 layers, convert 15-17 s + parse 11-14 s, peak memory about 3.5 GB (intermediate DXF 687 MB).
- Entity counts: model-space entities in acadrust equal what the DXF parser keeps (A: 2,517 Line + 27 LwPolyline + 16 Polyline2D + 8 Polyline3D = 2,568 paths; B: 25,469 + 759 + 5,025 = 31,253). The larger "all entities" counts include block definitions, which are only drawn through INSERTs. Nothing is lost between acadrust and the parser; the DXF writer drops nothing in model space.
- What is not measured: standalone ARC (before this change), CIRCLE, ELLIPSE, SPLINE, HATCH, dimensions, MTEXT, solids. The 357 (A) and 17,186 (B) "Polyline" items are polyface meshes (3D surfaces), correctly unsupported, not old-style 2D polylines.
- Neither drawing has equipment with a TAG attribute.

## Change
`cad::arc_as_span` and an `EntityType::Arc` arm in `parse_dxf`: a DXF ARC becomes one path span with bulge `tan(sweep/4)`, so existing arc measuring and routing apply. Refused (reported as "Arc (not measurable)"): non-finite or non-positive radius, empty or full sweep, normal other than +Z. Endpoints are rounded to 1e-9 units so an arc that ends where a line starts joins it (the network joins by exact coordinates).
Effect on file A: 98 arcs now measured (2,568 to 2,666 paths). File B: 9,603 arcs.
Tests: `crates/cad/tests/arc_entities.rs` (5, synthetic, built in memory).

## Known issues found, not fixed
- Polyline3D (5,025 in file B) is measured on x,y only, so its Z length is ignored. This understates a 3D length silently; needs a decision (refuse or measure in 3D).
- Joining stays exact-coordinate: real endpoints that differ by float noise will not join.
- B needs about 3.5 GB and 30 s: the UI import path has no size guard or progress message (not checked in the UI).
- Layer 0 or paper-space content, CIRCLE, ELLIPSE, SPLINE and block contents remain unmeasured.

## Checks
`cargo fmt`, `cargo clippy -p cablepath-cad --all-targets -D warnings`, `cargo test -p cablepath-cad` (68 tests) and `-p cablepath-app-core`: all pass. NOT RUN: Windows, UI window, CRITIC, ORACLE.

Next step: Windows window test of both files; decide the Polyline3D rule; add a size guard and progress message to import.

## Update: 3D lengths (branch claude/polyline3d-length, Mubeen chose "Measure in 3D")
`PlanPath.z` (elevation per point) for LINEs and 3D polylines; each span adds its rise, `hypot(plan length, dz)`. Flat drawings are unchanged. On the real files, paths with a rise: 128 (A) and 1,096 (B); summed path length changes +0.41% (A) and +0.25% (B).
Limits: nodes still join by plan (x, y) only, so a purely vertical span (same x, y at both ends) makes no edge and is not part of any route; a leg off the network stays a flat straight line; free picks have no elevation. 2D polylines keep their plan length (their Z is one constant elevation). Tests: `crates/cad/tests/polyline3d.rs` (synthetic).
