# ledwalltool feature-parity matrix (2026-12-20)

Source: `samandrsn/ledwalltool` v1.3.1, MIT, commit 58f0cfa (cloned read-only, nothing run). Plan: ADR-0009.
Status words: **DONE** (code and golden test in this repo), **PLANNED n** (slice n of ADR-0009), **EXTERNAL** (not recreated), **DROPPED** (with reason). Nothing is claimed beyond DONE rows. Manual comparison with the Swift app: NOT RUN (needs a Mac).

| # | ledwalltool feature | StageBay destination | Status |
|---|---|---|---|
| 1 | Panel library (67 panels, verified/estimated flag) | Video & LED catalog | DONE (`catalog`) |
| 2 | Custom panels, My Panels save/share | LED Wall Designer, JSON adapter | PLANNED 5 |
| 3 | Processor library (27 models: Brompton, Novastar, Colorlight, Artfox) | catalog | DONE |
| 4 | Processor profiles (own port count, capacity, JSON share) | catalog + project store | PLANNED 5 |
| 5 | Per-mode port capacity (frame rate, bit depth, card) | `port_capacity_rule` | DONE |
| 6 | Resolution, physical size, weight, power totals, BTU | `analyze` | DONE |
| 7 | Data runs: 9 patterns, start corner, chunking, recommend | `routing` | DONE |
| 8 | Hand-wired (custom) runs, pinned ports | `resolve`, checks | DONE |
| 9 | Port allocation, labels 1A-3 / 1-P3, distros, auto-distros | `analyze` | DONE |
| 10 | Backup/backfeed labels | `analyze` | DONE |
| 11 | Pixel, input, canvas fit and overlap checks | `analyze` findings | DONE |
| 12 | Power circuits, breaker/derate, 120/208/230/240 V | `circuit_capacity` | DONE |
| 13 | 2-4 fers, link limit per leg, leg labels | `analyze` | DONE (incl. per-circuit overrides) |
| 14 | Socapex grouping and positions | `analyze` | DONE (breakout BOM PLANNED 3) |
| 15 | Three-phase balancing, line amps | `analyze` | DONE (feeder size PLANNED 5, with the UI) |
| 16 | Wall split across processors / inside one canvas / painted zones | feeds | DONE (slice 2) |
| 17 | Rigging hardware, attach columns, weights | `Wall`, `RigItem` | DONE (inspector adds, edits and removes rig items, hand-set attach columns; tag drawing PLANNED 5) |
| 18 | Fiber to CVT10, optical outputs, converter labels, port limits | `analyze` | DONE (backup-fiber cable lines PLANNED 3) |
| 19 | Curves, hinges, headers, corner wings (geometry) | `geometry` | DONE (slice 3); inspector edits position, yaw/pitch/roll and a uniform column curve per-hinge column and row angles in the inspector, 2026-12-23) |
| 20 | Inputs: media server, computer, switcher, SDI; mosaic and checks | `MediaServer`, `mosaic` | DONE |
| 21 | Comp: stage layout, hand placement, slices | `comp` | DONE (Comp tab: SVG of walls and slices, hand placement, hide, comp size, slice table; mask PNG, labelled template SVG and slices CSV exports, panel-by-panel comp canvas with drag and snap, Size and Arrange menus, wall visibility: 2026-12-24; template as PNG PLANNED) |
| 22 | Equipment placement (processors, distros, converters, power distros), default spots | `equipment` | DONE (dragging is UI, PLANNED 5) |
| 23 | Cable lengths (route + slack + service loop, stock rounding, override) | Cable Manager, `Length` | DONE (slice 3): route, slack, loops, stock rounding, override, imperial default |
| 24 | Cable schedule and BOM (cables, fibers, trunks, backfeed, Socapex, fers, jumpers, spares) | `schedule` | DONE (CSV export of cables and parts: 6a; PDF PLANNED 6) |
| 25 | Cable labels: templates, Avery sheets, colours by screen/port/distro/phase/core, designer | `labels.rs` | DONE (engine: 10 sheet presets, 5 built-in templates, fields, colours, CSV; template editor in the Labels tab: duplicate a built-in, size, background, add/remove/reorder elements, text, font, colours; image elements and sheet PDF PLANNED) |
| 26 | Map, Resources, Processor Map, Comp, Labels, Inspector screens | Leptos workspace | PARTIAL (5b: Video & LED page with wall list, panel map, processors, totals, findings, tabs Data/Power/Cables/Labels/Parts; Processors tab with per-port load: 7; Comp & Mask rebuilt: 2026-12-24, slice 4a, see docs/handoffs/ledwall-comp-mask-2026-12-24.md; custom projection screens (StageBay addition): 2026-12-25, edit a screen in place: 2026-12-26, see docs/handoffs/ledwall-edit-screen-2026-12-26.md; Split Wall presets (2 to 4 left/right, 2 to 3 top/bottom, back to main; Inside One Canvas pieces PLANNED): 2026-12-26, see docs/handoffs/ledwall-split-wall-2026-12-26.md; distro strip above the Data map (chips, port circles, cable lengths): 2026-12-26, see docs/handoffs/ledwall-distro-strip-2026-12-26.md; comp template as PNG NOT PLANNED for now (SVG only, no renderer dependency); painting panels onto processors in the Processors layer: 2026-12-25, see docs/handoffs/ledwall-paint-processors-2026-12-25.md; hand-wiring of data and power runs (Custom wiring, New run, drag to add, Alt-drag to remove, Reverse, Clear, Delete run, data port pin): 2026-12-25, see docs/handoffs/ledwall-hand-wiring-2026-12-25.md, Resources circuits needed per voltage and would-fit-on hint: 2026-12-25, see docs/handoffs/ledwall-resources-hints-2026-12-25.md; Move run to processor (a Move run to selector on the Data layer instead of right-click): 2026-12-25, see docs/handoffs/ledwall-move-run-2026-12-25.md; final pass over every tab against the upstream screenshots (Start corner and Max per run for auto wiring, Processor and Server/Output columns in the slices table, 3D Front/Rear/Top/Side/Fit buttons): 2026-12-26, see docs/handoffs/ledwall-final-pass-2026-12-26.md; Add header on top and left and right wing (attached walls): 2026-12-25, see docs/handoffs/ledwall-add-attached-2026-12-25.md; label preview with template picker: 9; Comp tab and label element editor: 2026-12-23; 2D map rebuilt with Data/Power/Processors/Structure layers, run paths, arrows, run pills and zoom: 2026-12-23, slice 1 of the screen-by-screen rebuild, see docs/handoffs/ledwall-map-2026-12-23.md) |
| 27 | Drawing set PDF (title block, revisions, audience/rear views), pixel maps | `crates/export/src/led_pdf.rs` | PARTIAL (summary, data/power/rear maps per wall, cable schedule, BOM, pixel map per processor, title block; revisions table and tag drawings PLANNED; sheet count checked against upstream demo set only) |
| 28 | `.ledwall` file open/import | read-only adapter `import.rs` | DONE (6b: all 5 upstream samples open and match their own totals; unmapped sections are listed; label templates and room model not converted) |
| 29 | Demo projects (4 sets) | synthetic fixtures | PARTIAL (5b: editable starting point; 4 demo sets PLANNED 6) |
| 30 | 3D view with run paths and cable routes | canvas/WebGL view | DONE as an SVG orbit view (`view3d`: panels incl. curves and angles, gear boxes, data/power runs; drag, azimuth, elevation, zoom). Not WebGL, no per-panel picking |
| 31 | Units: feet/pounds everywhere, panel sizes in mm | UI formatting, `Length` | DONE in core (integer units); UI PLANNED 5 |
| 32 | Check for updates (GitHub API), About, What's New | none | DROPPED (network call; StageBay is offline) |
| 33 | Disclaimer on first launch and on sheets | About, exports | PLANNED 5 (notice file DONE) |
| 34 | Xcode project, icon tools, macOS entitlements | none | DROPPED (macOS packaging) |
| 35 | Upstream test suite (487 lines) | golden tests | Re-derived by hand, not copied; Swift tests NOT RUN |

Spec section 21/22 asks for the same for Flashback Player. That repository was not cloned in this slice (it is the user's own private repo and was not in this thread's scope); its matrix is tracked separately.
