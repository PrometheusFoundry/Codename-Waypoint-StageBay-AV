# Software audit: LED Wall Tool (samandrsn/ledwalltool)

Date: 2026-12-20. Owner: GIDEON, research group C (Claude Sonnet 5.5 session, no subagents). Status: PROPOSED, docs only. Feature rows: [`feature-matrix/ledwalltool.csv`](../feature-matrix/ledwalltool.csv).

**This audit does not duplicate the port.** The LED wall thread owns the port and its feature-parity matrix: [`docs/design/ledwalltool-parity-matrix-2026-12-20.md`](../../design/ledwalltool-parity-matrix-2026-12-20.md) (35 rows) and [`ADR-0009-led-wall-module.md`](../../decisions/ADR-0009-led-wall-module.md). The CSV here restates features in the spec 26.5 columns and cites the parity row number; the `Development Status` column copies the parity matrix and was **not independently re-checked**: `Complete` means the parity matrix says DONE, `In Progress` means a mix of DONE and PLANNED in that row, `Not Started` means PLANNED, DROPPED or not yet in the matrix.

**Verification tags.** `[SRC]` source-code verified, `[DOC]` documentation verified, `[OBSERVED]`, `[HANDS-ON]`, `[NYV]`. `[SRC]` means the Swift file was read, not compiled. The Swift test suite was **NOT RUN**: there is no Swift toolchain in the cloud. Nothing is `[HANDS-ON]`; the app is macOS-only.

**Source read.** Shallow clone of `github.com/samandrsn/ledwalltool` at commit `58f0cfa29e97e9b92dca374b5c3aa9c3efb66127` (same commit as the parity matrix), README, `docs/`, `DISCLAIMER.md`, `LICENSE`, `Packages/WallKit/Sources/WallKit/{Analysis,CableLengths,Routing,Labels,Catalog,Model,...}.swift`, one sample `.ledwall`. No script from the repository was run.

## 1. What it is

A native macOS app (version 1.3.1 per README, deployment target macOS 14, Swift 5, SwiftUI) that plans LED wall data and power before load-in: walls, processors, inputs, wiring, power, cable lengths, labels, drawings and a content comp. `[SRC][DOC]`

**Integration class: C, repository integration** (spec section 23), done as a Rust port of the logic, not a copy of the Swift app, per ADR-0009. The MIT licence allows it with the notice kept. `[SRC]`

## 2. Interface `[DOC]`

Sidebar with project, Map (2D with Data, Power, Processors and Structure layers), Resources, Processor Map, Comp and Mask, Labels designer, 3D view and an inspector; a status bar with a clickable list of errors and warnings; an Export menu. `[DOC]` Keyboard shortcuts documented include Shift-Command-L for labels. Interactions such as dragging runs and R to rotate gear are described in the README, not observed. `[NYV]`

## 3. Functional inventory

31 rows. See the parity matrix for the port status of each.

## 4. Technical architecture `[SRC]`

- `Packages/WallKit`: pure Swift logic (about 3,300 lines of source plus a 487-line test file with 30 test functions). Files: Model, Analysis, Routing, Catalog, Equipment, Geometry, CableLengths, Labels, Comp, DrawingOptions, Demos.
- `LEDWallTool/`: SwiftUI app, exporters, label renderer, project store; SceneKit 3D; XcodeGen `project.yml`. About 10,600 lines of Swift in total.
- No network dependency except an anonymous daily GitHub release check. `[DOC]` (README)
- Floating point is `Double` throughout the WallKit code read; lengths are metres. This is the main contrast with StageBay's integer-unit rules.

## 5. Algorithms `[SRC]`

- **Port capacity.** If a per-mode override matches frame rate, bit depth and receiving card, use it as is. Otherwise `px = base * 60 / frameRate`, halved above 8 bit where the model says so. Default 650,000 px per port at 60 Hz when no processor is set. (`Analysis.portCapacityRule`)
- **Circuit capacity.** `floor(volts * breakerAmps * derate / panelMaxWatts)`, capped by the panel's power-link limit unless a fered circuit applies it per leg. (`Analysis.circuitCapacity`)
- **Amps.** `W/120`, `W/208`, `W/(sqrt(3)*208)`, `W/230`, `W/240`, `W/(sqrt(3)*400)`. (`Analysis.amps`)
- **Data run shapes.** Eight shapes plus recommend: snake vertical and horizontal, raster vertical and horizontal, U, C, centre-out vertical and horizontal, as combinations of vertical, serpentine, even lines and from-centre flags. (`Routing`)
- **Cable length.** `route = |dx| + |dz| + |dy|` between two 3D points, then `estimate = route * (1 + slack%/100) + 2 * serviceLoop`, then round up to the next stock length for the medium, or to the next multiple of 5 past the longest. A typed override replaces it. (`CableLengths`)
- Where a 2D or 3D result depends on floats, StageBay's port re-derives it by hand and does not copy Swift tests (parity row 35).

## 6. File formats

- `.ledwall` is pretty-printed JSON. Top-level keys in the sample: cableOverrides, client, comp, designer, drawing, equipment, labelTemplates, name, panelTypes, processorProfiles, processors, servers, settings, titleBlock, venue, walls. **The sample has no version or format field**, so an adapter must be read-only, defensive, and tolerate missing or extra keys. `[SRC]`
- My Panels and processor profiles share as JSON files; label templates inside the project or in a user library. `[DOC]`
- Outputs: vector PDF drawing set, CSV cable schedule, label CSV, mask and template PNG. `[DOC]`

## 7. Integration and API

No network API and no scripting API. Exchange is by files only. `[DOC]` The parity matrix lists `.ledwall` open as a read-only adapter (row 28).

## 8. Workflows `[DOC]`

Open a demo, pick panels and processors, lay out walls, choose data and power patterns, assign processors and canvas positions, fix checks, place gear, set cable lengths, print labels, export the drawing set. Not reproduced hands-on.

## 9. What it does poorly or differently from StageBay

These are design differences, not criticisms of the app.

- **Silent length estimates.** Cable lengths are filled automatically from a Manhattan route and slack and rounded up. StageBay's contract says never silently fill a length and every result carries method, source and rule versions. Imported or ported estimates must be flagged as estimates, show the route, slack, loops and stock rounding as separate numbers, and stay overrideable. The parity matrix (row 23) already plans an explainable reimplementation. `[SRC]`
- **Floating point and metres** versus StageBay's integer micrometres, grams, milliamps and millihertz. `[SRC]`
- **macOS only** versus Windows and macOS for StageBay. `[DOC]`
- **No project database shared with other modules**; the file is a document. `[SRC]`
- Update check phones home; StageBay is offline (parity row 32 drops it). `[DOC]`
- The app says its figures may be incomplete and must be checked by qualified people; StageBay carries that disclaimer forward (parity row 33). `[DOC]`
- Several catalog entries are flagged as estimates (for example Artfox power); the verified flag must stay visible in StageBay. `[DOC]`

## 10. Licensing

MIT, Copyright (c) 2026 Sam Anderson (`LICENSE`), plus a disclaimer file. `[SRC]` Keep the notice in any ported file or table. Spec sheet data in the catalog comes from manufacturers; the manufacturers' own terms were not reviewed. `[NYV]`

## 11. Verification status and next steps

Source and docs read. The Swift tests were not run. Next: compare a few port outputs against the app on a Mac using the five sample `.ledwall` files (manual acceptance). A reviewer with the app should confirm the parity matrix rows marked DONE against real screens.

## Sources

Repository clone at `58f0cfa`; `docs/design/ledwalltool-parity-matrix-2026-12-20.md`; `docs/decisions/ADR-0009-led-wall-module.md`.
