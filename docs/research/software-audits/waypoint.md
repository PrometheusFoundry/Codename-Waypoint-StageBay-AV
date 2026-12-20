# Waypoint (StageBay core, formerly CablePath takeoff): software audit

Date: 2026-12-20. Owner: GIDEON (assembly thread). Status: PROPOSED. This is **our own application**, so it is audited from its source, not from documentation. Per Mubeen's section 00 it is the foundation: nothing here is to be rewritten without a documented reason. Feature rows: `../feature-matrix/waypoint.csv`.

Evidence: **Source-code verified** where a file or line is named. **Hands-on tested: none by this thread** (no build was run; the cloud container did not compile or launch the app). Earlier threads' end-to-end screenshots exist under the project files; they are context, not proof for this report. Test counts below are counts of `#[test]` annotations by search, **not** a test run.

## Inspection of the current state (section 00.2 checklist)

| # | Item | Finding (main at c97fc51) |
|---|---|---|
| 1 | Repository | Rust workspace, edition resolver 3, 11 library crates plus two apps; `Cargo.toml` lists the members |
| 2 | Architecture | Pure domain crate, adapters behind it, DTO crate, an `app-core` orchestration layer, SQLite store, Leptos UI in a Tauri 2 shell. CLAUDE.md rule: domain calculation independent of UI, persistence and parsers |
| 3 | Implemented | See the table below |
| 4 | Incomplete | Equipment catalogue with ports, rack elevations, LED wall, mapping, media, cue engine, networks, integrations (all NOT STARTED or partial per `docs/roadmap/master-spec-2026-12-20.md`) |
| 5 | UI/UX | Dark CAD-style workspace, bottom workspace bar, command palette, configurable shortcuts, FR/EN (per handoffs; not re-checked here) |
| 6 | Database | SQLite via `rusqlite` bundled; 15 forward-only migration entries; migrations run under `BEGIN IMMEDIATE` after a backup copy; stable IDs; immutable results (`crates/project-store/src/lib.rs`) |
| 7 | Dependencies | `dxf` 0.6.x, `acadrust` 0.6.9 (MPL-2.0), `calamine` 0.39.0, `rust_xlsxwriter` 0.94.0, `zip` 9.10.0, `sha2`, `rusqlite` 0.43; dependency purpose, licence and maintenance cost are recorded in ADRs |
| 8 | Decisions | ADR-0001 CAD ingestion (Proposed), 0002 desktop stack, 0003 slack percent and joins (Accepted), 0004 measurement service (Accepted), 0005 XLSX, 0006 PDF, 0007 archive, 0008 DWG spike (Proposed) |
| 9 | Reusable | Everything below. Especially: the integer micrometre length type, the measurement service, the project store, archive/backup, export crate, pull-sheet reconcile, signalflow link checks |
| 10 | Documented state | This audit plus `docs/roadmap/master-spec-2026-12-20.md` |

Size by crate (files, lines of Rust, counted 2026-12-20): app-core 37 and 12,119; project-store 20 and 7,072; domain 8 and 4,939; export 10 and 2,882; pullsheet 7 and 2,615; inventory 6 and 2,601; cad 6 and 2,396; app-dto 6 and 2,253; labels 2 and 447; signalflow 2 and 355; timing 2 and 305. 1,011 `#[test]` annotations across crates and apps (counted by search).

## A. Interface

Per handoffs: ten workspaces on a bottom bar, command palette, named layouts, pane resize, Live mode, language selector. This audit did not run the UI; interface claims are **Not yet verified** by this thread. See the Resolve audit for the target philosophy.

## B. Functional workflows (existing)

Import a drawing (DXF; DWG spike), confirm or calibrate units, trace routes (shared runs, arcs, free points), assign cable types from the library or inventory, apply slack and stock rules, review validation findings and dispositions, import and reconcile pull sheets, export CSV, XLSX, PDF, annotated DXF and labels, back up and archive. Implementation files exist for each (`crates/cad`, `domain`, `app-core`, `pullsheet`, `export`, `labels`, `project-store`). Behaviour in the running app is Not yet verified here.

## C. Technical architecture

- Domain: `crates/domain` (`lib.rs` slack and stock rules; `measure.rs` measurement service). Lengths are integer micrometres; exact factors for in, ft, yd, km, so metric and imperial add with zero error (ADR-0004). Every sum is capped at 2^53 µm (`MAX_EXACT_UM`).
- Adapters: `cad` (DXF, DWG), `pullsheet` (CSV, XLSX, text PDF), `export`.
- Persistence: `project-store` with `measurement.rs`, `sources.rs`, `validation.rs`, `show.rs`, `signal.rs`, `workspace.rs`, `archive.rs`, `backups.rs`.
- Orchestration: `app-core`.
- UI: `apps/desktop-ui` (Leptos, Trunk), `apps/desktop-tauri/src-tauri` (Tauri 2).

## D. Algorithms

- Slack: `ceil(path × percent_bp / 10 000)` in integer µm, then held between min and max, as one contribution of kind Slack with policy id and revision (ADR-0003; `slack_contribution` in `crates/domain/src/lib.rs`).
- Stock choice: smallest stock length at least the required length; join the fewest cables beyond the longest stock (ADR-0003 text).
- Arc length from bulge: `c·θ/(2·sin(θ/2))`, θ = 4·atan(bulge) (`crates/cad/src/lib.rs`).
- Signal-flow limits are data supplied by the caller; unmeasured cables are reported unmeasured (`crates/signalflow`).
Independent verification of these formulas by a second implementation: **NOT RUN** by this thread.

## E. File formats

Reads: DXF, DWG (spike), CSV, XLSX and ODS (calamine), text PDF. Writes: CSV, XLSX, PDF, annotated DXF, label PDF, project archive `.zip` with SHA-256 manifest, SQLite backups. See `docs/format-support-matrix.md`. Real client files: none tested; only synthetic fixtures.

## F. Licensing and limits

Own code. Third-party notices still needed in the installer for `acadrust` (MPL-2.0) and ACadSharp (MIT) per ADR-0008.

## G. Limits in the current core (relevant to the expansion)

- No equipment/port entity: the signalflow `Device` has only an id and name; ports and signal types are free strings (`crates/signalflow/src/lib.rs`).
- No asset or media model, no cue model beyond a schedule (`crates/timing`).
- Single-drawing coordinate system; block, OCS, xref transforms not applied (ADR-0001).
- Real DWG from AutoCAD untested; real client pull sheets untested.

## H. Integration points for the expanded platform (PROPOSED)

Reuse, do not rewrite: keep `domain`, `cad`, `pullsheet`, `export`, `project-store` unchanged in behaviour; add new tables by new migrations; grow `signalflow` into the equipment/port model rather than a second signal-flow engine; build the cue engine on `timing`; add an `integration` boundary crate for OSC, MIDI and network adapters rather than putting them in `app-core`.

## I. Evidence ledger and gaps

Source-code verified: crate list and sizes, Cargo members and dependencies, migration mechanism, slack function location, integer µm constant, signalflow policy, DXF header handling and unsupported-entity struct. Not verified by this thread: running behaviour, UI, test pass state (a clean `cargo test` was not run).

## Sources

All files named above, in this repository at c97fc51, plus `docs/roadmap/master-spec-2026-12-20.md` and the ADRs in `docs/decisions/`.
