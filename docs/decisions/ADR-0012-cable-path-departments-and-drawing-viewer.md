# ADR-0012: Cable path departments and the whole-drawing viewer

Status: PROPOSED (draft PR, awaiting user review). Date: 2026-12-22.

## Context
Cable Path must show the entire imported DWG/DXF like DWG TrueView (pan, zoom,
layers, fit to extents) and let a technical director draw cable paths per
department (Electrical, Audio, Video, Lighting) that feed the one project
database and the exports. The old plan pane drew only measurable lines
(about 40k of 220k entities on the 85 MB real drawing).

## Decision
1. **Viewer.** New crate `cablepath-view` turns DXF/DWG bytes (via the existing
   acadrust dependency) into a compact display list ("SBV1"). The UI draws it
   on a canvas under the existing SVG (`viewer.js`, no dependencies, offline).
   Display only: **nothing in the viewer measures**; lengths still come from
   the core's traced polylines. Unsupported kinds (hatch, 3D solids, meshes,
   surfaces...) are counted and reported, never silently dropped.
2. **Departments.** Migration 26: table `cable_departments` (key, position,
   names fr/en, colour, visible; seeded electrical, audio, video, lighting)
   and nullable `traced_routes.department`. Independent of show-file
   departments. Colour and visibility are display only and never change a
   length (tested). Adding a department refuses a duplicate key.
3. **Outputs.** Takeoff has a Department column, grouping by department with
   core totals, bulk assign (all or nothing); CSV/XLSX/PDF get a Department
   column after Plan; the annotated DXF puts each department on layer
   `STAGEBAY-<KEY>` with its colour.

## Consequences
No new third-party crate. Migration number 26 may need renumbering if another
open PR lands a migration first. The DWG build takes about 35 s on the 85 MB
sample (async, cached in memory per session).
