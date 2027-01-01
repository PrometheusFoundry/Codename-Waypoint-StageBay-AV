# Master functional spec: status map and phased roadmap

Owner: GIDEON. Date: 2026-12-20. Status of this document: PROPOSED, awaiting the project owner's review.
Source: "CABLEPATH AV – Complete Functional Specification" (20 sections) sent 2026-12-20. The older, narrower plan stays in `docs/roadmap.md`; module order is in `docs/design/integration-plan-2026-12-19.md`.

Nothing here is built by this change. It maps the spec onto the repository and proposes an order. Statuses come from the crates and UI modules present on `main` (4cb03d1) plus the language selector in PR 88. DONE means a tested, merged feature. Real-client-file, real macOS and external-product claims are marked separately.

## 0. Status update, 2027-01-01 (main bb73461)

The table in section 1 is the 2026-12-20 snapshot and is kept for history. Since then the following were merged (read from the code on main; nothing here was run in a real window unless a handoff says so).

| Spec section | Now |
|---|---|
| 2 System Designer | Gear page with a 431-model catalogue, ports, matrix routing, groups, patch diagrams (`crates/gear`, `crates/library`, `gear_ui.rs`, `diagram_ui.rs`); rack planner with stacking and rear-panel patching (`crates/rack`); IP list (`crates/ipplan`); gear list with cases, bundles, spares (`crates/gearlist`) |
| 4 LED Wall Designer | ledwalltool port in `crates/ledwall` and `ledwall_ui.rs` (parity matrix `docs/design/ledwalltool-parity-matrix-2026-12-20.md`), with label templates, label pictures, rigging tags and a drawing-revisions table |
| 5 Projection | throw, lens and camera cones in `crates/rigging`. No edge-blend or warp calculator |
| 6, 8, 10 Media server, playback | Flashback engine hosted in `crates/showplayer` on the Media Server page, with a cue workspace (`media_server_ui.rs`) |
| 7 Audio console | Audio page (`audio_ui.rs`, `crates/audio`): strips, processing, scenes, OSC link |
| 9 Show control | `crates/showctl` Cues page: memo, wait, light, OSC, server, media, control, lower third, still, slide, text, timer, fade, group, go to, countdown; hotkey and clock triggers |
| 11, 13 Network | IP list, NDI source discovery and preview, Art-Net and sACN monitor (`crates/signalnet`). AES67 not present |
| 14 Documentation | label sheets, cue sheet PDF, LED drawing set PDF, documentation PDF with document stamps |
| 19 Navigation | ten workspaces on a bottom bar (`workspace_state.rs`) |

Still missing on main: carts in the project cue list (the player pane has its own), a docked preview in the Media Server cue workspace, per-device locks in the show file, equipment asset register / check-out / maintenance (ADR-0021 plans compatibility rules only), library overrides across projects, AES67, control surfaces. Left out by the owner: MIDI and timecode triggers (2026-12-27), CAD drawing editor and deliveries from AV OFFICE (2026-12-22).

## 1. Spec sections against the repository

| # | Spec section | Status | What exists / what is missing |
|---|---|---|---|
| 1 | Project and core | PARTIAL | DONE: SQLite project store with migrations, backups, restore-as-new, archive zip with SHA-256 manifest, units (ft-in primary, metric), command palette, configurable shortcuts, FR/EN selector (stage 1, PR 88). Missing: collaboration, plugin system, Engineering/Production/Live mode shell. |
| 2 | System Designer (GearConnect-like) | PARTIAL | `crates/signalflow` (devices, links, checks) with store and UI section. Missing: equipment catalogue with ports, rack elevations, drag-and-drop canvas, power and weight budgets. GearConnect used from public pages only. |
| 3 | Cable Manager (CablePath/Waypoint) | DONE for takeoff, PARTIAL overall | DONE: DXF import, DWG spike (synthetic file only), calibration, traced and shared routes, cable library + CSV, pull sheet CSV/XLSX/PDF with reconciliation, takeoff manager, validation, CSV/XLSX/PDF and annotated-DXF export, labels crate. Missing: real AutoCAD DWG proof, connector/patch-panel model. |
| 4 | LED Wall Designer | NOT STARTED | Only the window restyle was taken from ledwalltool (MIT). No tile/processor model, pixel maths or power/data layout. The LED wall work owns it. |
| 5 | Projection and video mapping | NOT STARTED | No throw/lens/blending calculators. |
| 6 | Visual media server (Resolume-like) | NOT STARTED | Decision needed: build, or control an external server. Proposed: control (OSC/MIDI), not build. |
| 7 | Audio console (Mixing Station-like) | NOT STARTED | Proposed: control surface over vendor protocols, no DSP in StageBay. |
| 8 | Audio playback and sound design | NOT STARTED | Needs a media-asset model first. |
| 9 | Show control and cue management (QLab-like) | PARTIAL | `crates/timing` (schedule, running slot, time/duration parsing) and run-of-show storage with `show_ui`. No cue types, triggers, GO engine or media references. External playback integrations are out of scope unless they use a public, documented interface. |
| 10 | Playback production (PlaybackPro-like) | NOT STARTED | Depends on 6, 8, 9. |
| 11 | Network designer | NOT STARTED | Signal flow has links but no IP/VLAN plan. |
| 12 | Equipment manager | PARTIAL | `crates/inventory` (stock lengths per cable family). No asset register, checkout or maintenance. Labels crate can print identifiers. |
| 13 | Networked audio/signal integration (Dante, AES67, NDI) | NOT STARTED | Proposed: device-list import/export only until a licensed SDK is approved. |
| 14 | Documentation and reporting | PARTIAL | CSV, XLSX, PDF, annotated DXF, labels, archive. Missing: signal-flow and rack PDFs, show paperwork templates. |
| 15 | Integrations table | NOT STARTED | Proposed: file exchange first, then OSC/MIDI; terms check per product. |
| 16 | Advanced (AI assistant, collaboration, 3D) | NOT STARTED | The shipped app is offline with no hosted AI, so an AI assistant is excluded unless a local, optional, user-approved model is agreed. |
| 17 | Hardware and control surfaces | NOT STARTED | Needs MIDI/HID access from the Tauri shell. |
| 18 | Settings and app management | PARTIAL | Units, shortcuts, language, backups. Missing: update channel, signing/notarisation (needs approval), per-module toggles. |
| 19 | Navigation tree (13 groups) | PARTIAL | Sidebar has Dashboard, Projets, Plans, Takeoff, Bibliothèque, Rapports, Validation, Réglages plus signal and show sections. The 13-group tree is not built; UI layout belongs to the LED wall work. |
| 20 | 10-phase order | see section 4 | |

Platform status: Windows build and walkthrough VERIFIED for earlier builds, newest build only PARTIALLY VERIFIED; macOS NOT RUN (no Mac, no paid CI).

## 2. Shared project-data model (proposal)

One SQLite project database (existing `project-store`, forward-only migrations, integer µm lengths, stable IDs, append-only history where results are approved). Every module reads and writes the same entities.

- **Equipment**: `equipment_type` (model, ports, power W, weight, size) and `equipment_item` (instance, name, location, rack position). Cable stock in `inventory` stays a specialisation.
- **Ports and signal flow**: `port` (belongs to equipment, signal kind, direction) and `link` (port to port, optional cable ref). Existing signalflow devices and links migrate onto this.
- **Cables and routes**: existing cables, routes, shared runs, library types. Takeoff stays the source of length.
- **Spaces**: drawings, scales, calibration (existing); equipment may carry a plan position.
- **LED walls**: `led_wall` (tile type, columns/rows, processor, canvas px, power/data counts) referencing equipment types.
- **Assets**: `asset` (path, SHA-256, kind, duration); originals preserved, never overwritten.
- **Cues**: `cue_list`, `cue` (type, trigger, duration, target equipment or asset). The run-of-show and `timing` crate become the first cue list.
- **Findings**: validation results stay derived from data.

Carried-over rules (CLAUDE.md): deterministic, traceable calculations; no invented values; staged imports; explicit units; offline.

## 3. Three modes over one database

- **Engineering**: design and calculation (cables, signal flow, LED, network). Today's app.
- **Production**: prep and paperwork (pull sheets, labels, reports, equipment readiness, cue authoring).
- **Live**: reduced, high-contrast, read-mostly show view (run of show, cue GO, status). Never blocks on long tasks, does not edit design data, reopens the last state after a crash.

Modes are views and permissions over the same data, not separate stores. The mode switch is a shell concern (LED wall work); this roadmap fixes only the data contract.

## 4. Proposed phases

Differs from the spec's 10 phases in one respect: prove what exists on real files before widening.

| Phase | Content | Depends on | Exit evidence |
|---|---|---|---|
| A | Finish the core: language stages 2+, real DWG and real pull sheet (authorised, sanitized), Windows walkthrough on the newest build, macOS by hand | PR 88, samples | Walkthrough shots, tests |
| B | Equipment and port model (new migration), move signalflow onto it, equipment manager basics, rack list report | A | Migration tests, golden reports |
| C | Signal-flow designer UI, patch/connector model, documentation PDFs | B | Window check |
| D | LED wall designer (ledwalltool ideas under MIT), power and data counts | B, LED thread | Golden calculations |
| E | Cue engine: cue types, triggers, asset references, local playback | B, asset model | Timing tests, soak test |
| F | Live mode shell | E | Crash-reopen test |
| G | Network designer, networked-audio device list import/export | B | Fixtures |
| H | Projection and mapping calculators | D | Golden calculations |
| I | Integrations by file exchange, then OSC/MIDI, control surfaces | E | Per-integration terms check |
| J | Collaboration, 3D, optional local AI | all | One ADR each |

## 5. Risks and open decisions for the project owner

1. Build or control: media server (6) and audio console (7). Recommendation: control external products, do not reimplement.
2. AI assistant (16) conflicts with the offline, no hosted AI rule. Needs an explicit decision.
3. External playback-tool integration is out of scope unless a public, documented interface is later approved.
4. Licences: ledwalltool MIT; cable-planner proprietary (ideas only); align GPL-3.0 (ideas only); acadrust MPL-2.0 needs a third-party notice in the installer; GearConnect public pages only.
5. Collaboration implies a sync layer, which conflicts with local-first unless optional.
6. Very large scope for one maintainer: ship a usable build per phase before starting the next.
