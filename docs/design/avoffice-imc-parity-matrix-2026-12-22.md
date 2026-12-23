# Parity matrix: AV OFFICE and I MISS CUE in StageBay

Date: 2026-12-22. Status labels per the build contract. "Have" is from a code and docs
search of main at 839215a, not a run of the app. Source: manuals and `DEMO.avoffice` structure
(see `docs/research/av-office-and-i-miss-cue-analysis.md`). Every row is NOT RUN until a slice ships.

Slices: **D** Documentation (racks, IP, gear list, cases), **L** device library and diagram,
**S** server control and cue types, **R** rigging CAD, **E** LED extras, **I** importers,
**X** export.

## AV OFFICE
| # | Function | Slice | Have |
|---|---|---|---|
| A1 | Project save, open, undo/redo, autosave restore, unsaved dot | n/a | Have (StageBay store, backups) |
| A2 | Locks per area, per device, per CAD part | D | Missing (showfile ownership is different) |
| A3 | FR/EN switch, exports follow it | n/a | Have |
| A4 | Device library by category with colours, search, collapse | L | Missing (video gear) |
| A5 | Product lines with models sorted by RU, model menu | L | Missing |
| A6 | Typed ports, colour by connector, out-to-in rule, same-cable-family rule, adapter added to list | L | Part (`signalflow` links, `gear` check_patch) |
| A7 | Cards per processor slot, card tables | L | Missing |
| A8 | Matrix routing, resolution inheritance | L | Missing |
| A9 | Generic device with user connectors, rack height | L | Part (`gear` items, modules) |
| A10 | Groups that move together | L | Missing |
| A11 | Per-port IP, resolution, note; reference frequency on sync devices | L | Missing |
| A12 | Camera/CCU/RCP, lens lists, recorders, frame sync, Theatrixx, Folsom, media servers with real ports | L | Missing |
| A13 | Fibre connector and mode, automatic fibre lines | L, D | Missing |
| A14 | Server software licence lines (Resolume, Smode) | D | Missing |
| A15 | Sub-diagrams VIDEO, NETWORK, SYNCHRO, AUDIO/TIMECODE, USB, POWER from MASTER | L | Part: MASTER and the six sub-diagrams drawn per tab on the Gear page, devices draggable and saved, SVG export (slice L3, NOT RUN in a real window) |
| A16 | Power diagram with distro, UPS, Socapex load percent | L, E | Part: load percent per source from typed watts and capacities, unknown never zero (slice L4); no Socapex circuits, 120/208 V or LED wall link yet |
| A17 | Rack builder: RU, bays, drag with RU highlight, arrows, accessories | D | Missing |
| A18 | Half, third, quarter, fifth width devices | D | Missing |
| A19 | Stacking racks, distros and UPS cases | D | Missing |
| A20 | Patching from rear view, rear panel editor, photo overlay | D | Missing |
| A21 | Front/rear rack drawings, colour or line | D, X | Missing |
| A22 | LED screens: tile catalog, cols/rows, removed tiles, sections, bumpers, floor frames, duplicate | E | Part (`ledwall`; compare `ledwalltool-parity-matrix`) |
| A23 | LED DATA per port with percent and backup | E | Part |
| A24 | LED POWER per Socapex circuit, 120/208 V, load, distro link | E | Part |
| A25 | Pixel map canvases, sections, cut, ID/DATA/COLORBAR PNG | E, X | Part (pixel map SVG exists) |
| A26 | LED weight and power table | E | Part |
| A27 | Rigging CAD: several CADs, truss, rigging, slings, hoists, risers, stage, racks, projectors, cameras | R | Missing |
| A28 | Lens cones, lens shift, generic projector and camera | R | Missing |
| A29 | Curved screens, groundstack, wind brace, floor guide | R | Missing |
| A30 | Four views plus eight perspectives, measure, snap, grid, select, group, assemblies | R | Missing |
| A31 | Hoist weight per group with engineer notice | R | Missing (needs approved wording) |
| A32 | Gear list: auto-count from all tabs, sections, spares, prepared box | D | Part (pull list, LED BOM) |
| A33 | Cases: ranges `1-20`, `1:60`, own case rules, LED tile cases, racks as cases, weights, labels | D | Missing |
| A34 | Spare-cable case 5 or 10 percent | D | Missing |
| A35 | Deliveries by date and address, group by delivery | D | Missing |
| A36 | Bundles: colour code, length, bundle count box | D | Missing |
| A37 | Bundle path in 3D with slack, rounded to existing length | D, R | Part (takeoff measures, joins) |
| A38 | IP list by network, two-way sync, duplicates | D | Missing |
| A39 | Whole-project PDF, Excel, patch sheet | X | Part |
| A40 | Library overrides saved across projects | L | Part (inventory import) |
| A41 | Read and write `.avoffice` | I | Missing |

## I MISS CUE
| # | Function | Slice | Have |
|---|---|---|---|
| M1 | Server list with online light, add, edit, simulation server | S | Part: `ServerKind`, simulation server (slice S1); list, light and storage not yet |
| M2 | Smode: bridge, HTTP, OSC; params, banks, timelines, markers | S | Part: pure browse and orders in `showctl::servers::smode` (slice S1), no network yet, NOT RUN on Smode |
| M3 | Resolume: REST browse of layers, clips, columns; OSC fallback | S | Part: pure browse, REST and OSC orders in `showctl::servers::resolume` (slice S1), no network yet, NOT RUN on Arena |
| M4 | Cues follow renames and moves; NOT FOUND state | S | Part: lookup by server id, never by name (`servers::resolve`), tested on fixtures |
| M5 | Art-Net triggers for Resolume columns | S | Part (`showctl` DMX; trigger item maps to one channel order, slice S1) |
| M6 | DMX lights: values, fades, ON/OFF | S | Have (`showctl` lights, patch) |
| M7 | OSC commands: address, ON/OFF values, ranges, test | S | Part |
| M8 | Cue building by drag, multi-element cues, executors per timeline | S | Part |
| M9 | ON, OFF, value per element; unwritten keeps going | S | Part |
| M10 | Cue types GO TO, Countdown, Link, macros F1 to F4 | S | Part: engine only (slice S1), no stored kinds or screen yet |
| M11 | GO, BACK, GO TO number, PANIC, STOP ALL, set next | S | Part (`go`, `panic`, standby) |
| M12 | Jump and BACK restore state of earlier cues | S | Part: engine `jump` and `back` (slice S1). BACK semantics are an ASSUMPTION, see handoff |
| M13 | Global GO key F13 to F24 and Mac F13 to F20 | S | Part (not verified on macOS) |
| M14 | Running clips with remaining time, red last 10 s, show clock and countdown | S | Part (`running`, `timing`) |
| M15 | Colour blocks, notes, copy, undo, rename | S | Part |
| M16 | Cue sheet PDF with notes | X | Missing |
| M17 | Save as file, archive of older lists, error log | S | Part |
| M18 | Read I MISS CUE show `.json` | I | Missing (needs a sample) |
| M19 | Smode bridge script, copy from app | S | Missing |

## Rules for every slice
Own ADR or note if it changes data. Synthetic fixtures only. Handoff file. Windows result
and macOS result stated separately. No claim past demonstrated fixtures.

## Slice ownership, files and migration numbers (reserved to avoid collisions)
CORRECTION (coordinator, 2026-12-22): reserved ranges do not work. Take the NEXT FREE
migration number when the PR is ready and renumber on rebase; add new tables to the upgrade
fixture tests that DROP later tables (`changes.rs`, `showfile.rs`, `showfile_departments.rs`).
The ranges below are only a rough order, not a reservation.

**Correction (slice S, 2026-12-22):** the reserved gaps do not work. The store only runs
migrations above the version a project already has, so a migration that lands later with a
lower number would never run on a project already upgraded past it, and the upgrade tests
expect versions 1 to latest with no gap. Take the next free number when the PR is ready
(slice S used 29 and 30) and renumber on rebase if another slice got there first.

| Slice | Thread scope | New crates / main files | Migrations |
|---|---|---|---|
| D | racks, IP list, gear list, cases, deliveries, bundles, locks | `crates/rack`, `crates/ipplan`, `crates/gearlist`, `apps/desktop-ui/src/rack_ui.rs`, `ip_ui.rs`, `cases_ui.rs` | 29 to 33 |
| L | video device library, diagram ports, sub-diagrams | `crates/library` (data plus source refs), changes in `gear`, `signalflow` | 34 to 37 |
| S | server control and cue types | `crates/showctl` (new `servers/` module), `app-core/src/showcontrol.rs` | 38 to 41 |
| R | rigging CAD, lens cones, hoist weights | `crates/rigging` | 42 to 45 |
| E | LED additions (A22 to A26) | `crates/ledwall` | 46 to 47 |
| I | `.avoffice` and cue JSON importers | `crates/avoffice` (reader, pure), `crates/imcshow` (reader, pure), app-core adapter wiring | none (stages through the existing import diff); 48 if a staging table is needed |
| X | cue sheet PDF, rack drawings, whole-project PDF | `crates/export` | none |

Slice I is owned by the project-thread that wrote this matrix. All others are started by
the coordinator after this PR merges.

## Added from the pasted spec (secondhand, checked against the manual where noted)
| # | Function | Slice | Have |
|---|---|---|---|
| P1 | Findings model: severity, category, source module, status, justification; never auto-dismiss | D, L | Part (`validation` for takeoff only) |
| P2 | Cross-module sync by domain services and events, revision aware, stale marking | D, L | Missing |
| P3 | Reusable equipment configurations (assemblies/"ensembles"; manual: assemblies are CAD parts only) | L | Missing |
| P4 | Export header: production, revision, date, language, type, stale or unapproved flag | X | Part |

## Scope decision (Mubeen, 2026-12-22): data only, no editor, no logistics
- A27, A29, A30 (CAD drawing editor, views, snapping, assemblies of parts): OUT, CADcraft.
- A28 lens cones and A31 load estimates: IN as calculations on equipment data, with the
  engineer-approval notice (slice R becomes a calculation crate, no drawing surface).
- A33 cases (as equipment-per-case requirement data) and A34 spare percentage: IN as data.
- A35 deliveries by date and address: OUT (logistics).
