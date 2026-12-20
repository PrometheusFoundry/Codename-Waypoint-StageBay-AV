# Architecture analysis: the expanded StageBay around the existing core

Owner: GIDEON (research assembly). Date: 2026-12-20. Status: PROPOSED, awaiting Mubeen's review. Docs only; no code is changed.
Inputs: Mubeen's section 00 (this is an existing project that evolves, nothing is rewritten without a documented reason), sections 21 to 26, the 17 audits in `software-audits/`, `feature-matrix.xlsx`, ADR-0001 to 0009 and the repository at main `5a32061`.
Labels: Source-code verified (read in this repository), Documentation verified (read in a named doc), Not yet verified. Nothing here is Hands-on tested.

## 1. Inspection of the existing state (section 00.2)

| # | Item | Finding |
|---|---|---|
| 1 | Repository | Rust workspace (resolver 3). 12 crates: `domain`, `cad`, `app-dto`, `app-core`, `project-store`, `pullsheet`, `inventory`, `export`, `labels`, `signalflow`, `timing`, `ledwall`; plus `apps/desktop-ui` (Leptos) and `apps/desktop-tauri/src-tauri` (Tauri 2). Source-code verified |
| 2 | Architecture | Pure domain crate, adapters behind it, DTOs, an orchestration crate (`app-core`), SQLite store, UI in a Tauri shell. CLAUDE.md rule: domain calculation independent of UI, persistence and parsers |
| 3 | Implemented | Takeoff core (DXF, units, calibration, traced and shared routes, slack and stock rules, validation, pull-sheet reconcile, exports, labels, backups, archive); LED wall planning logic as a crate (`ledwall`, 14 files, 8,146 lines, ported from ledwalltool under MIT) |
| 4 | Incomplete | Equipment and port model, network plan, asset and media model, cue engine, integration transports, Live-mode data, mapping calculators, 13-group navigation tree |
| 5 | UI and UX | Dark CAD workspace, bottom workspace bar, command palette, shortcuts, FR/EN, named layouts, Live mode (per handoffs; not re-checked) |
| 6 | Database | SQLite with 15 forward-only migrations under `BEGIN IMMEDIATE` after a backup copy; stable ids; immutable results; archive zip with SHA-256 manifest. Show cues are a table (name and duration) since migration 15 per ADR-0009 |
| 7 | Dependencies | `dxf`, `acadrust` (MPL-2.0), `calamine`, `rust_xlsxwriter`, `zip`, `sha2`, `rusqlite` bundled; purpose and licence recorded in ADRs |
| 8 | Decisions | ADR-0001 to 0008, plus two files both numbered ADR-0009 (LED wall module, Accepted for the core; Flashback and Media Server, PROPOSED). The duplicate number should be fixed by their owners |
| 9 | Reusable | All of it. See section 3 |
| 10 | Documented state | `software-audits/waypoint.md` (state at the first assembly) and this table (newer) |

Branch note: `showctl-core`, `showctl-store` and `showctl-appcore` branches exist (a cue model and engine for ADR-0009) but are not on main, so they are not counted as shipped.
Test note: 1,080 `#[test]` annotations by search. This is a count, not a test run.

## 2. What 17 audits say about design

1. **No reference product keeps cues, equipment, cables and signal flow in one database.** QLab, Ableton, Companion, MadMapper, PlaybackPro and ledwalltool each keep show or project data in their own file. This is StageBay's reason to exist and the main design driver.
2. **Many products are Mac only** (QLab, PlaybackPro, ledwalltool). A Windows-first crew can reach them only over the network. Control by protocol (OSC, WebSocket, HTTP, MIDI) is therefore the workable path.
3. **Control surfaces are documented for seven products** (QLab OSC, Resolume OSC/REST/WebSocket, Mixing Station REST/WebSocket/OSC, Companion HTTP/OSC/REST, OBS WebSocket v5, TouchDesigner OSC/WebSocket, MadMapper OSC task addresses) and **not documented** for PlaybackPro (Plus X commands unread) or Ableton (no OSC server found). Never invent an address; build from each product's dictionary.
4. **Exposed control ports are an operational risk.** Audits found no authentication by default for Mixing Station's API, Resolume's web server defaulting to all interfaces, and Companion's admin password covering only its admin UI. The integration framework must default to local-only, allow-lists and writes off, and warn when a target is open.
5. **File formats are proprietary or unspecified** for most products (`.qlab5`, `.als`, `.toe`, MadMapper projects, Mixing Station scenes, Dante presets, `.vwx`, DWG). Open or documented exceptions: DXF, GDTF, MVR, `.showplayer` and `.ledwall` (JSON, our own), Companion exports. No compatibility is assumed; each interchange needs a spike on user-supplied files.
6. **Float versus integer.** ledwalltool uses `Double` metres; StageBay uses integer micrometres, grams, milliamps and millihertz. The port already follows StageBay's rule.

## 3. Shared services (section 26.8): one of each

| Shared service | Exists today | Proposal (reuse first) |
|---|---|---|
| Project database | `project-store` (migrations, backups, archive, SHA-256 originals) | Keep. Every new entity arrives as a forward-only migration. No second store |
| Equipment database | `inventory` (cable stock by family), `ledwall::catalog` (67 panels, 27 processors), `signalflow::Device` (id and name only) | One `equipment_type` and `equipment_item` model with ports, power, weight, size. LED panels and processors become equipment types; cable stock stays a specialisation. GDTF import for fixtures through an adapter, never as the internal format |
| Media library | None. Flashback identifies media by path with no hash (audit finding) | Asset register in `project-store`: path, SHA-256, kind, duration, originals preserved. Reuses the hashing already done for registered drawings |
| Signal-flow and routing model | `signalflow` (devices, links, signal as a free string, caller-supplied limits), `ledwall::routing` (data runs), takeoff routes | Grow `signalflow` into the port model rather than add a second engine. A link joins two ports; its physical layer is a takeoff route with a measured length. Limits stay data supplied by the caller |
| Documentation engine | `export` (CSV, XLSX, PDF, labels, annotated DXF), `ledwall::schedule` | One report definition layer over project data; module reports (cable schedule, BOM, patch list, rack list) are definitions, not new exporters |
| Event and cue system | `timing`, `show_cues`, Live mode, `showctl` on branches | Single cue list: the run of show is the first cue list (memo cues). Cue targets point at equipment items, assets or external outputs |
| Integration framework | None | New `integration` boundary crate: transport adapters (OSC, MIDI and MSC, WebSocket, HTTP, Art-Net and sACN) with fake servers for tests. Per-target "profiles" list only documented addresses. Pure: no UI, no persistence |

## 4. One example end to end (section 00.3)

| Step | Where it lives | State |
|---|---|---|
| Engineer defines an LED wall | `ledwall` (analysis, geometry, comp) | Crate exists; UI by the LED thread |
| Equipment requirements | `equipment_item` rows created from the wall | Missing: shared equipment tables |
| Processor configuration | `ledwall::analysis` port capacity | Exists |
| Video signal flow | `signalflow` links between processor, media server, source | Partial; needs ports |
| Network requirements | IP and VLAN plan | Missing |
| Data distribution | `ledwall::routing` | Exists |
| Power distribution | `ledwall` circuits and 2 to 4 fers | Exists |
| Cable schedule and lengths | `ledwall::lengths` plus takeoff `Length` | Exists; estimates must stay labelled, never silently filled |
| Media canvas | `ledwall::comp` | Exists |
| Playback outputs | output rows, asset register | Missing |
| Show-control destinations | cue targets | Missing |
| Documentation | report definitions | Partial |

Information is entered once: the wall creates equipment items, links, runs and circuits from one definition, and every report reads them.

## 5. Build, connect or reuse (summary; the full table is in `integration-strategy.md`)

- **A native:** cable engineering, equipment and ports, signal flow, LED calculations, documentation, cue list and Live mode, mapping geometry calculators, asset register.
- **B external:** QLab, Resolume, Mixing Station, Companion, OBS, TouchDesigner, MadMapper, Dante (documentation only), Ableton (tempo only), PlaybackPro (pending the Plus X command guide).
- **C repository:** ledwalltool (MIT, ported to `crates/ledwall`), Flashback Player (own app; hybrid option in ADR-0009, PROPOSED).
- **Reference only:** DaVinci Resolve (UI philosophy), AutoCAD and Vectorworks (via DXF, DWG spike, GDTF and MVR), GearConnect.

## 6. Rules carried unchanged

Deterministic and traceable calculations; integer units; no invented lengths; units, method, source, rule and engine versions recorded; staged transactional imports; offline runtime with no required network call or hosted AI; originals preserved; imported text is data. A third-party product that StageBay only talks to is never described as recreated.

## 7. Risks

- Scope: very large for one maintainer. Each phase must produce a usable build before the next starts.
- Two-process show playback (StageBay plus Flashback or another engine) needs crash-behaviour and latency tests that have not been run.
- Licences: see `integration-strategy.md` section 5 and the Licensing sheet. Ableton Link (GPLv2+) and OBS (GPL-2.0) block source reuse; Dante terms are unread.
- Hands-on testing of every external product is NOT RUN; it needs a PC session with the applications installed (plan in `development-roadmap.md`).

## 8. Decisions needed from Mubeen

1. Confirm the principle: control external media servers and consoles (B), do not rebuild them.
2. StageBay's own licence (needed before any GPL decision on Link or align).
3. Fix the duplicate ADR-0009 numbering; confirm hybrid playback (Flashback as engine, StageBay as control) or choose another option.
4. AI assistant: excluded by the offline rule unless a local, optional model is agreed.
5. Collaboration: stays out of scope unless an ADR makes it optional and local.
