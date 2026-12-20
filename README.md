<div align="center">

**English** · [Français](docs/readme/README.fr.md)

# 🎛️ StageBay

### *Every metre of cable, explained.*

> **StageBay is the one-stop shop for AV technicians.** Cable takeoff is the foundation, and more modules are planned on top of it. **CablePath** is the cable takeoff module. The product was renamed from "CablePath AV" on 2026-12-19; crate names, the app identifier and file formats are unchanged.

| Module | What it covers | Status |
|---|---|---|
| **CablePath** (core) | Drawings, measured routes, takeoff, pull sheets, stock, validation, exports, backups | ✅ Built · synthetic data |
| **Labels** | Cable labels on Avery sheets, `{field}` fill, CSV of fields | 🧪 Built (`crates/labels`): model, takeoff rows to labels, label-sheet PDF, export from the app. Printed sheet sizes UNVERIFIED; window and printing NOT RUN |
| **Show playback** | Exchange with [Flashback Player](https://github.com/ahmedibnmubeen-ops/flashback-player) | 📋 Planned. No writer is on `main` (an earlier README listed `crates/showplayer`, which is not in the repository). Scope still to be confirmed ([integration plan](docs/design/integration-plan-2026-12-19.md)) |
| **Signal flow** | Devices, links with metre limits, findings in Validation | 🧪 Partial (`crates/signalflow`, migration 14, a screen). No ports, rack or drag-and-drop canvas. Limits for HDMI, SDI and Dante UNVERIFIED |
| **LED wall** | Wall sizing, processors, data and power runs | 📋 Planned. Only the window restyle took ideas from ledwalltool |
| **Timing and sync** | Run of show, countdown clocks | 🧪 Partial (`crates/timing`, migration 15, a Conduite card, a Live Mode workspace with clock and cue countdown). No cue triggering; the live clock NOT RUN in a real window |

The plan and the licence review of the reference repos are in [`docs/design/integration-plan-2026-12-19.md`](docs/design/integration-plan-2026-12-19.md). Credits are at the [bottom of this page](#credits-and-references).

**Turn AV drawings and pull sheets into a cable takeoff you can actually defend:<br>
measured routes on the drawing, a clean cable list for the crew, and a receipt for every length.**

[![Rust](https://img.shields.io/badge/Rust-2024_edition-000000?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Leptos](https://img.shields.io/badge/UI-Leptos_0.8-EF3939?style=for-the-badge)](https://leptos.dev/)
[![Tauri](https://img.shields.io/badge/Shell-Tauri_2-24C8D8?style=for-the-badge&logo=tauri&logoColor=white)](https://tauri.app/)
[![WebAssembly](https://img.shields.io/badge/WASM-654FF0?style=for-the-badge&logo=webassembly&logoColor=white)](https://webassembly.org/)

[![Offline](https://img.shields.io/badge/runtime-100%25_offline-2EA44F?style=for-the-badge)](#-the-rules-we-dont-break)
[![No cloud](https://img.shields.io/badge/cloud_calls-zero-2EA44F?style=for-the-badge&logo=icloud&logoColor=white)](#-the-rules-we-dont-break)
[![Windows · macOS planned](https://img.shields.io/badge/platform-Windows_·_macOS_planned-0078D6?style=for-the-badge&logo=windows&logoColor=white)](docs/decisions/ADR-0002-desktop-stack.md)
[![Status](https://img.shields.io/badge/status-prototype_·_synthetic_data-F59E0B?style=for-the-badge)](#-where-we-are-right-now)

<sub>Built by an AV technical director at the Palais des congrès de Montréal, for crews who want a reason behind every number.</sub>

</div>

---

## 📑 Contents

- [🎬 The pitch](#-the-pitch)
- [🧾 A length with receipts](#-a-length-with-receipts)
- [🖥️ What it looks like today](#️-what-it-looks-like-today)
- [🧭 At a glance](#-at-a-glance)
- [🛠️ Features: built vs on the bench](#️-features-built-vs-on-the-bench)
- [🧱 Architecture](#-architecture)
- [📜 The rules we don't break](#-the-rules-we-dont-break)
- [📍 Where we are right now](#-where-we-are-right-now)
- [🗺️ Roadmap](#️-roadmap)
- [🚀 Build it yourself](#-build-it-yourself)
- [🗂️ Repo map](#️-repo-map)
- [🤖 How it's built](#-how-its-built)
- [❓ FAQ](#-faq)

---

## 🎬 The pitch

Picture load-in day. Ballroom, three rooms, forty speaker drops, a rack in the back corner.
Somebody asks: *"Why is this run 30 metres and not 25?"*

The usual answer is a shrug, a spreadsheet nobody else understands, and a tech's gut.
**StageBay's answer is a breakdown:**

> The route is **18.4 m** measured off the drawing, plus a **6 m** vertical rise and **1.5 m** of
> approved slack. That's **25.9 m** required, so we pull a **30 m** stock cable from catalogue
> `CAT-2026-01`. Every number links back to the drawing entity or the approved rule it came from.

And when there's no evidence for a length? The app **does not guess**. It says
**`UNRESOLVED`** in big red letters, tells you why, and blocks approval until a human fixes it.

That's the whole philosophy: **deterministic, traceable, reviewable, offline.**

---

## 🧾 A length with receipts

Every calculated length is a stack of named contributions. Nothing hides in a fudge factor.

```text
Route R-001                                   source                     length
──────────────────────────────────────────────────────────────────────────────────
  segment S1                                  synthetic.dxf#S1           12.400 m
  segment S2                                  synthetic.dxf#S2            6.000 m
                                                          measured path  18.400 m
  + vertical rise                             VerticalTransition r1       6.000 m
  + slack                                     Slack r1                    1.500 m
                                                        required length  25.900 m
  ➜ selected stock                            catalogue CAT-2026-01      30.000 m
```

<sub>Numbers from the synthetic `R-001` fixture of the calculation core's tests.</sub>

Under the hood:

- 📏 **Lengths are integer micrometres**, not floats. No rounding drift, no `0.1 + 0.2` surprises.
- 📐 **Imperial is the team's primary display:** feet and inches to 1/16 in, rounded up. Metric is supported everywhere ([ADR-0004](docs/decisions/ADR-0004-measurement-service.md)).
- 🧮 **Units are explicit.** A drawing with no declared units does not get silently treated as millimetres.
- ✅ **Rules only count when approved.** A slack rule with no approver and date is excluded and flagged. Slack is a percentage with a min and max per cable family, and needs approval ([ADR-0003](docs/decisions/ADR-0003-slack-percent-and-cable-joins.md)).
- 🧷 **Every contribution carries a source reference**, so a reviewer can walk back to the evidence.

---

## 🖥️ What it looks like today

The current workspace, captured in a real Tauri window on Linux with synthetic files only.

<table>
<tr>
<td width="50%" align="center"><b>📐 Plan view and route tracing</b></td>
<td width="50%" align="center"><b>🧾 Takeoff and pull sheet reconciliation</b></td>
</tr>
<tr>
<td><img src="docs/screenshots/plan-workspace-synthetic.png" alt="Plans: synthetic arc-tray DXF with cable C-001 traced along a measured arc, shared run PC-01, route details with the length NON RÉSOLU until a cable type is chosen, takeoff table below"></td>
<td><img src="docs/screenshots/takeoff-reconciliation-synthetic.png" alt="Takeoff: five cables from a synthetic PDF pull sheet, reconciliation listing lines without a traced route and MON-09 missing its destination"></td>
</tr>
<tr>
<td>A route traced on the drawing and measured in ft-in (arc included), reused through shared run <code>PC-01</code>. No cable type yet, so the total stays <b>NON RÉSOLU</b>.</td>
<td>A pull sheet applied after review. Reconciliation reports what doesn't match (no route yet, a missing destination) and changes nothing on its own.</td>
</tr>
</table>

<details>
<summary><b>More screens</b></summary>
<br>
<img src="docs/screenshots/pullsheet-review-synthetic.png" alt="Pull sheet review for a synthetic two-page PDF: header line, column mapping with sample values, page-named issues, lines to add, Apply and Cancel">
<br><sub>Pull sheet review (synthetic PDF): header line, column mapping, issues named by page, then Apply.</sub>
<br><br>
Earlier screens:
<a href="docs/screenshots/command-center-synthetic.png">command centre</a> and
<a href="docs/screenshots/plan-tracing-synthetic.png">first plan tracing</a> (2026-11-17), and the first prototype,
<a href="docs/screens/ui-resolved.png">resolved route R-001</a> and
<a href="docs/screens/ui-unresolved.png">unresolved route R-002</a>.
</details>

---

## 🧭 At a glance

| | |
|---|---|
| 🎯 **What** | Local-first desktop app for AV cable route takeoffs and cable lists |
| 👷 **Who** | AV system designers, technical directors, production crew, and whoever signs off the takeoff |
| 📥 **Inputs** | DXF plans (import, plan view, route tracing). Pull sheets as CSV/TXT, Excel/OpenDocument, and text PDF (experimental). Rental-house stock CSV. Cable library CSV. DWG and PDF drawings are not supported yet |
| 📤 **Outputs** | Cable list and route takeoff exported to CSV, XLSX and PDF, in the project's units. Frozen, approved revisions are planned |
| 🦀 **Stack** | Rust everywhere: pure domain and adapter crates, Leptos UI compiled to WASM, Tauri 2 desktop shell |
| 🔌 **Network** | None at runtime. No hosted AI, no telemetry, no account, no API keys |
| 🧪 **Data in this repo** | Synthetic fixtures only. Real client drawings and pull sheets never go in git |

---

## 🛠️ Features: built vs on the bench

Honest labels only. Built means automated tests and cloud runs on synthetic data. Nothing is claimed beyond that.

| | Feature | Status |
|---|---|---|
| 🧮 | Deterministic calculation core: segments, vertical transitions, slack, measured-before-stock, integer µm | ✅ Built · automated tests on synthetic data |
| 📦 | Stock-length selection from a versioned catalogue, plus rental-house stock import | ✅ Built · synthetic data |
| 🚩 | Findings (errors block, warnings explain); unresolved lengths stay unresolved | ✅ Built |
| 🧷 | Provenance on every contribution (source ref, rule ID, catalogue revision) | ✅ Built |
| 📐 | DXF import in the app, plan view, route tracing on the drawing | ✅ Built · synthetic DXF |
| 📏 | Bulge arcs measured, free points, drawing-unit confirmation and calibration (*Étalonner*) | ✅ Built · synthetic DXF |
| ✏️ | Route editing: retrace, drag, insert and delete handles | ✅ Built · synthetic data |
| 🔗 | Shared runs (`PC-nn`) reused by several cables | ✅ Built · synthetic data |
| 📚 | Cable library: own types and lengths, archive, history, CSV import/export | ✅ Built · synthetic data |
| 💾 | Project store: `*.cablepath` folder, SQLite, migrations 1–15, backup before migrating, save/reopen, undo | ✅ Built · synthetic data |
| 🧾 | Pull sheets: staged preview and diff before apply, header choice, manual column mapping, saved reading per template | ✅ Built · CSV/TXT, XLSX/XLS/ODS (ADR-0005) |
| 🔗 | Pull sheet ↔ route links, reconciliation findings (missing endpoint, quantity mismatch, no route) | ✅ Built · synthetic data |
| ✍️ | Manual edits kept beside original values, with append-only history | ✅ Built · synthetic data |
| 📄 | Text PDF pull sheets | 🧪 Experimental (ADR-0006). Scans refused. No real client PDF tested |
| 📤 | Exports: CSV, XLSX, PDF in the project's units | ✅ Built · synthetic data. Exports of edited values NOT RUN |
| 🖥️ | Desktop UI in French: dashboard, projects, plans, takeoff, library, reports, settings | ✅ Built · synthetic data |
| 🪟 | Tauri 2 shell with 78 thin `#[tauri::command]` functions (counted in `apps/desktop-tauri/src-tauri/src/lib.rs`) over the application core | ✅ Built · checked in a real Linux window. Windows run of latest stages NOT RUN |
| 💾 | Backups: a checked copy on demand (Settings), a backup before updates, restore as a new project | 🧪 Built, partial (PARTIALLY VERIFIED in its handoffs) · synthetic data. Real Tauri window NOT RUN ([handoff](docs/handoffs/gideon-restore-2026-12-19.md)) |
| 🗂️ | Takeoff manager: sort, group, multi-select, bulk type, bulk from/to, selection export | ✅ Built · synthetic data |
| ✅ | Validation: project checks with fixes, shown in the takeoff and before export, warning dispositions in exports | ✅ Built · synthetic data |
| ⌨️ | Command palette and configurable keyboard shortcuts | ✅ Built · synthetic data |
| 🏷️ | Cable labels: Avery layouts, `{field}` fill, CSV, rows from the takeoff, label-sheet PDF, export from the app | 🧪 Built · synthetic data. Sheet sizes UNVERIFIED on a printed page. Window, printing and PDF viewer NOT RUN. The labels-UI handoff did not run the desktop-ui tests (a compiler crash on that PC) |
| 🗄️ | Project archive: zip with database, originals, exports and a SHA-256 manifest, with verify | ✅ Built · checked in a real Linux window with synthetic data (ADR-0007). Windows and macOS NOT RUN. No restore from an archive |
| 📑 | Pull list (*liste de sortie*) from gear inventory with a shortage check, CSV | ✅ Built · synthetic data. Device profiles (stage 2) not started. Windows NOT RUN |
| 📤 | Annotated DXF export: route polylines and length labels on a layer | 🧪 Built · opening in a CAD viewer NOT RUN |
| 🧱 | DWG spike: read a synthetic DWG by conversion ([ADR-0008](docs/decisions/ADR-0008-dwg-import-spike.md)) | 🧪 Spike only. Real AutoCAD DWG NOT RUN. Not shipped; decision open |
| 🔌 | Signal flow: devices, links, metre limits, findings in Validation | 🧪 Partial · synthetic data. UI tests and a real window NOT RUN |
| ⏱️ | Run of show (*Conduite*) and Live Mode workspace | 🧪 Partial · synthetic data. No cue triggering. Start time and window clock NOT RUN |
| 🌐 | French and English interface (selector, French-keyed catalogue, slices 1 to 4a) | 🧪 Partial. Exports files stay French (decision pending). English window on Windows NOT RUN |
| 🧭 | Workspace shell: ten bottom-bar workspaces, resizable panes, text size, explorer tree and takeoff tabs | 🧪 Built in handoffs as unit/SSR-tested UI. Real-window screenshots NOT RUN for most; several workspaces are concept layouts marked *à venir* |
| 🧩 | LED wall, projection, media server, audio, network design, equipment manager | 📋 Planned ([master roadmap](docs/roadmap/master-spec-2026-12-20.md), PROPOSED) |
| 🕰️ | Immutable takeoff revisions and approval workflow | 📋 Planned |
| 📜 | Edit-history display in the UI | 📋 Planned |
| 📄 | PDF drawings (import, calibration, tracing) | 📋 Planned |
| 🧱 | DWG direct reading | ⛔ Deferred ([ADR-0001](docs/decisions/ADR-0001-cad-ingestion.md), still proposed) |
| 📈 | Historical list comparison (evidence only, never changes a length) | 📋 Planned |
| 🎛️ | Live takeoff (revamp spec §10) | 📋 Planned · next stage |
| 🔒 | Acceptance on a real AutoCAD drawing and a real pull sheet | ⛔ Blocked: needs an authorised, sanitised sample |
| 🏟️ | Shared rule and catalogue packs per venue for multi-TD teams | 💡 Proposed |

---

## 🧱 Architecture

Clean layers, one direction of dependency. The maths never knows a UI, a database or a file format exists.

```mermaid
flowchart LR
    subgraph Inputs["📥 Inputs"]
        DXF["DXF plans"]
        PDFD["PDF drawings"]
        PULL["Pull sheets<br/>CSV · XLSX · text PDF"]
        STOCK["Rental stock CSV<br/>library CSV"]
    end

    subgraph Adapters["🔌 Adapters"]
        CAD["crates/cad<br/>DXF plan adapter"]
        PS["crates/pullsheet<br/>pull sheet reader"]
        INV["crates/inventory<br/>stock families"]
        EXP["crates/export<br/>CSV · XLSX · PDF"]
        DB[("crates/project-store<br/>SQLite *.cablepath")]
    end

    subgraph Core["🧠 Core"]
        APP["crates/app-core<br/>application layer"]
        DOM["crates/domain<br/>pure calculation, integer µm"]
        DTO["crates/app-dto<br/>UI contract"]
    end

    subgraph Desktop["🖥️ Desktop"]
        UI["apps/desktop-ui<br/>Leptos → WASM"]
        SHELL["Tauri 2 shell"]
    end

    DXF --> CAD
    PDFD -.-> CAD
    PULL --> PS
    STOCK --> INV
    CAD --> APP
    PS --> APP
    INV --> APP
    APP <--> DB
    APP --> DOM
    DOM --> DTO --> UI --> SHELL
    APP --> EXP

    classDef built fill:#14532d,stroke:#22c55e,color:#fff
    classDef planned fill:#3f3f46,stroke:#a1a1aa,color:#fff,stroke-dasharray: 5 5
    class DOM,DTO,APP,UI,SHELL,DB,CAD,PS,INV,EXP,DXF,PULL,STOCK built
    class PDFD planned
```

<sub>🟩 built (synthetic data, tested) · ⬜ dashed = planned. PDF drawings are the only planned input.</sub>

Why this stack? It's all in [ADR-0002](docs/decisions/ADR-0002-desktop-stack.md): a small installer,
a Rust core that reuses the proven DXF spike, and UI types shared with the core (`app-dto`) so the screen
can't drift from the maths. CAD strategy
(DXF R2000+ first, direct DWG deferred) is in [ADR-0001](docs/decisions/ADR-0001-cad-ingestion.md), which is still marked proposed.
Spreadsheets and PDF pull sheets are covered by [ADR-0005](docs/decisions/ADR-0005-xlsx-pull-sheets.md) and [ADR-0006](docs/decisions/ADR-0006-pdf-pull-sheets.md).

---

## 📜 The rules we don't break

These are the non-negotiables. They're in [`CLAUDE.md`](CLAUDE.md) and enforced in review.

| | Rule |
|---|---|
| 🛜 | **Runs offline.** No hosted AI, cloud service, paid API, telemetry or required network call. Ever. |
| 🎲 | **No guessing.** Missing evidence stays `UNRESOLVED`. A length is never invented or silently filled. |
| 🧾 | **Every result is traceable:** units, method, sources, rule and catalogue versions, engine version, override history. |
| ✍️ | **Humans review before approval.** Editable takeoff, then a frozen revision, then export. The frozen-revision step is still planned. |
| 🗄️ | **Originals are sacred.** Raw parsed values kept; imports are staged, transactional, repeatable, and diffed. |
| 📚 | **History is evidence, not a model.** Past cable lists can be compared, never used to quietly change lengths. |
| 🧱 | **Pure domain.** Calculations don't depend on UI, persistence or parsers. Formats live behind adapters. |

---

## 📍 Where we are right now

> **TL;DR:** the calculation core, project store, DXF tracing, libraries, exports and pull sheets are
> built and tested on synthetic data. Revisions and approval come next. Real client files are still blocked.

- 🧠 **Calculation core:** pure Rust, integer micrometres, measured before stock. Sums above 2^53 µm are refused, never rounded.
- 📐 **Plan view and tracing:** DXF import in the app, routes traced on the drawing, bulge arcs measured, unit confirmation and calibration. Demonstrated on synthetic DXF only.
- 💾 **Project store:** `*.cablepath` folder with SQLite, migrations 1–15, a backup before any migration, save, reopen and undo.
- 📚 **Libraries and stock:** cable library with CSV import and export, and rental-house stock import.
- 🧾 **Pull sheets:** staged reading with a diff before apply, column mapping, reconciliation findings, and manual edits kept beside the original values.
- 📤 **Exports:** CSV, XLSX and PDF in the project's units. PDF pull sheets are experimental.
- 🧪 **Checks:** `cargo test --workspace --exclude cablepath-desktop-tauri` gave 476 passed, 0 failed on 2026-11-28 (cloud Linux). Later handoffs record higher counts, the newest being 553 passed, 0 failed in the archive handoff (2026-12-19); a fresh run on 2026-12-20 (main at a815e6e, cloud Linux, `--locked`) gave 618 passed, 0 failed ([handoff](docs/handoffs/gideon-docs-refresh-2026-12-20.md)). The latest handoffs also report clippy, a wasm32 build and a real Tauri window driven on Linux with synthetic inputs.
- 💾 **Backups and around:** checked backup on demand, backup before updates, restore as a new project. Also the takeoff manager, validation, command palette and shortcuts.
- ⚠️ **Not run:** the latest stages on Windows (NOT RUN). Any real client file (NOT RUN).
- 🧩 **Platform modules (PRs 52 to 100):** labels with PDF export, signal flow, run of show, a Live Mode workspace, a pull list, a project archive, an annotated DXF export, a DWG spike, a French/English selector and a restyled workspace shell. Each is partial and synthetic-only; see the table above and the [handoffs](docs/handoffs/).
- 📋 **Still open:** immutable revisions and approval, edit-history display, PDF drawings, shipping DWG, historical comparison, live takeoff (revamp spec §10), and everything in the [master roadmap](docs/roadmap/master-spec-2026-12-20.md) beyond the above.
- ⛔ **Blocker:** real acceptance needs one authorised, sanitised sample drawing and pull sheet on the PC. Nothing from a client is ever committed.

Everything here runs on **synthetic data**. No real venue or client drawing has been imported yet,
and we don't claim support for anything we haven't demonstrated. The evidence for each stage is in the
[handoffs](docs/handoffs/), for example [pull sheet PDF reading](docs/handoffs/gideon-pullsheet-pdf-2026-11-28.md)
and [route editing](docs/handoffs/gideon-route-editing-2026-11-25.md).

---

## 🗺️ Roadmap

Next, in order of dependency:

1. **Revisions and approval:** immutable takeoff revisions, a frozen revision that a person approves, and export of approved output.
2. **Edit history in the UI:** show the override trail that the store already keeps.
3. **Live takeoff** (revamp spec §10) and the remaining milestones.
4. **Platform modules:** finish signal flow (ports, rack, canvas) and the run of show (cue triggering), then the LED wall, and the Flashback Player exchange once its scope is confirmed. The proposed phase order (A to J) is in [`docs/roadmap/master-spec-2026-12-20.md`](docs/roadmap/master-spec-2026-12-20.md); it awaits Mubeen's review.
5. **Later:** PDF drawings, direct DWG (only after the licensing decision), historical list comparison, a Windows run of the latest stages, a macOS check by hand, and acceptance on real samples.

The milestone-by-milestone plan, with dependencies, evidence and blockers, is in
[`docs/roadmap.md`](docs/roadmap.md). Its item statuses were refreshed on 2026-12-20 (see its section 0); the
handoffs remain the evidence. The original plan is
[`docs/av-cable-calculator-implementation-plan.md`](docs/av-cable-calculator-implementation-plan.md).

---

## 🚀 Build it yourself

**You'll need:** Rust 1.97+ (2024 edition). For the UI build, also
[`trunk`](https://trunkrs.dev/) 0.22 and the `wasm32-unknown-unknown` target.

```sh
# 🧪 Run the test suite (domain, DTOs, app core, project store, pull sheets, export, UI tests).
# The Tauri crate is excluded here because it embeds apps/desktop-ui/dist, which is not in git.
cargo test --workspace --exclude cablepath-desktop-tauri

# 🎨 Build the Leptos UI to WASM (browser demo build)
rustup target add wasm32-unknown-unknown
cargo install trunk --locked --version 0.22.0
cd apps/desktop-ui
trunk build --release        # output in apps/desktop-ui/dist

# 📐 Poke the DXF spike with a synthetic ballroom
cd ../../spikes/cad-ingest-spike
cargo test
cargo run -- ../../fixtures/synthetic/dxf/synthetic-ballroom-mm-r2018.dxf AV-CABLE-ROUTE
```

```sh
# 🪟 Build the desktop app and its NSIS/MSI installers (needs tauri-cli 2).
# dist/ must exist first: build the UI with the tauri feature, then the shell.
cargo install tauri-cli --locked --version "^2"
cd apps/desktop-ui
trunk build --release --no-default-features --features tauri --config Trunk.toml
cd ../desktop-tauri
cargo tauri build
```

The synthetic test fixtures are tracked in git: DXF drawings under `fixtures/synthetic/dxf/` and the
pull sheet files under `crates/pullsheet/tests/fixtures/`. Real drawings and sheets stay out of git.

In VS Code, `.vscode/tasks.json` has these as one-click tasks.

---

## 🗂️ Repo map

```text
StageBay/
├─ 🧠 crates/domain/            pure, deterministic length calculation (integer µm, units)
├─ 📐 crates/cad/               DXF plan adapter: geometry for display and traced routes (pure)
├─ 🔗 crates/app-dto/           the contract between core and UI
├─ ⚙️ crates/app-core/          application layer: ProjectWorkspace, reconciliation, library, inventory, pull sheet flow
├─ 💾 crates/project-store/     versioned SQLite project folder (*.cablepath), 15 migrations
├─ 🧾 crates/pullsheet/         pull sheet reader: CSV/TXT, Excel/OpenDocument, text PDF (pure)
├─ 📦 crates/inventory/         rental-house product list → cable families with stock lengths (pure)
├─ 📤 crates/export/            CSV, XLSX and PDF export (pure, deterministic)
├─ 🏷️ crates/labels/            cable label sheets, field fill, CSV (pure)
├─ 🔌 crates/signalflow/        devices, links, metre-limit findings (pure)
├─ ⏱️ crates/timing/            run of show: cues, schedule, running cue (pure)
├─ 🖥️ apps/desktop-ui/          Leptos 0.8 UI (CSR → WASM), French and English labels, render tests
├─ 🪟 apps/desktop-tauri/       Tauri 2 shell (src-tauri): thin commands, installers
├─ 📐 spikes/cad-ingest-spike/  throwaway offline DXF reader (Phase 0, not in the workspace)
├─ 🧪 fixtures/synthetic/       fabricated drawings with hand-checked answers
├─ 🧪 scripts/                  dev-time helpers: fixture generators and WebDriver e2e (never shipped)
├─ 🎨 assets/                   brand assets
└─ 📚 docs/
   ├─ cablepath-av-claude-code-starter-brief.md   product brief (source of truth)
   ├─ av-cable-calculator-implementation-plan.md  implementation plan
   ├─ roadmap.md                milestones and dependencies
   ├─ decisions/                ADRs 0001–0008
   ├─ handoffs/                 every worker's status report
   ├─ format-support-matrix.md  what we can read, and how sure we are
   ├─ screenshots/              synthetic screenshots used in this README
   └─ screens/                  first prototype screenshots
```

---

## 🤖 How it's built

StageBay is built with an AI-assisted crew, under a strict contract:

- **GIDEON** (lead orchestrator) plans, verifies and integrates.
- **FORGE** implements against golden tests GIDEON writes first.
- **CRITIC** reviews read-only and files findings.
- **ORACLE** (Haiku) researches sources and reports what it could and could not confirm.
- Every worker leaves a handoff in [`docs/handoffs/`](docs/handoffs/), and every claim carries a status:
  `VERIFIED`, `PARTIALLY VERIFIED`, `UNVERIFIED`, `BLOCKED`, `NOT RUN`…

AI helps **write** the code. It is **never** a runtime dependency of the app you install.
Roles are in [`AGENTS.md`](AGENTS.md), models in [`docs/model-registry.md`](docs/model-registry.md).

---

## ❓ FAQ

<details>
<summary><b>Will it guess a length if the drawing is incomplete?</b></summary>
<br>
No. That's the point. An unmeasurable segment (a spline or an unsupported entity today, a missing waypoint tomorrow) makes the
whole route <code>UNRESOLVED</code>, with a finding that says exactly why. Approval is blocked until a
person resolves it.
</details>

<details>
<summary><b>Does it read DWG?</b></summary>
<br>
Not directly. DXF is what works today, exported from your CAD tool; the DXF import is tested on synthetic R12 and R2018 files only. Direct DWG is
deferred until the licensing question is answered. See <a href="docs/decisions/ADR-0001-cad-ingestion.md">ADR-0001</a>.
</details>

<details>
<summary><b>Can it read our pull sheets?</b></summary>
<br>
CSV/TXT and Excel or OpenDocument workbooks are read, always through a staged preview and diff. Text PDF pull sheets are
experimental (<a href="docs/decisions/ADR-0006-pdf-pull-sheets.md">ADR-0006</a>): tested on synthetic PDFs only. Scanned PDFs are refused. Real client files have not been tested.
</details>

<details>
<summary><b>Does it need the internet?</b></summary>
<br>
No. The installed app makes no network calls: no AI, no telemetry, no licence server. Your drawings
never leave your machine.
</details>

<details>
<summary><b>Can I use our old cable lists to "teach" it?</b></summary>
<br>
Historical lists are comparison evidence. The app can show where a new takeoff differs from a past one
and help you write an explicit rule, but nothing silently adjusts a calculated length. Historical comparison itself is still planned.
</details>

<details>
<summary><b>Mac or Linux?</b></summary>
<br>
Windows first. Older stages were tested on a real PC (main @ 0492f6c: 380 workspace and 210 UI tests pass; installers built and the app run on synthetic data). There is no paid CI: GitHub-hosted runs are off (manual trigger only). macOS is planned but NOT RUN and not supported today. The free way to check it is by hand on a Mac you own: install Rust, Trunk and `wasm-bindgen-cli 0.2.129`, run `cargo test --workspace --locked`, then `cargo tauri build` (the `.app`/`.dmg` config is in `tauri.macos.conf.json`). Details: [docs/platforms.md](docs/platforms.md).
</details>

## Credits and references

Licences below were read from GitHub or the crate metadata on 2026-12-19. Nothing here is legal advice. The Avery sheet sizes in `crates/labels` are unverified against a printed sheet.

### Reference repositories

| Repository | Licence | How it was used |
|---|---|---|
| [samandrsn/ledwalltool](https://github.com/samandrsn/ledwalltool) | MIT (© 2026 Sam Anderson) | Ideas only: cable label model, label sheet slot logic, checks wording. Independent Rust code, no code copied (`crates/labels`). |
| [samandrsn/StreamingTimerSync](https://github.com/samandrsn/StreamingTimerSync) | MIT | Reviewed, not used yet. Planned for the timing and sync module. |
| [larszu/cable-planner](https://github.com/larszu/cable-planner) | Proprietary, all rights reserved | Public feature list only, as a market check. No code, assets or design used. |
| [FedyaLight/align](https://github.com/FedyaLight/align) | GPL-3.0 | Reviewed for ideas only. No code used. |
| [GearConnect](https://gearconnect.ca/) | Proprietary web app | Public home and pricing pages only. No login, scraping or assets. Feature ideas only. |
| [Dhi13man/avsync](https://github.com/Dhi13man/avsync), [HuxerUI/Lib-Media](https://github.com/HuxerUI/Lib-Media), [TristonYoder/macAdminTools](https://github.com/TristonYoder/macAdminTools) | MIT | Reviewed, not used. |
| [n1m21n/Infinite](https://github.com/n1m21n/Infinite), [BlazeWild/Hav-Cocap](https://github.com/BlazeWild/Hav-Cocap) | Other / none found | Reviewed, not used. Not relevant to cable takeoff. |
| [stingalleman/awesome-audiovisual](https://github.com/stingalleman/awesome-audiovisual), [awelist/awesome-audiovisual](https://github.com/awelist/awesome-audiovisual) | CC0 / none found | Link sources only. No text copied. |

### Third-party crates

| Crate | Licence | Used for |
|---|---|---|
| calamine | MIT | read Excel pull sheets |
| [acadrust](https://github.com/hakanaktt/acadrust) 0.6.9 | MPL-2.0 | read DXF and DWG drawings. Used unmodified as a dependency; its source stays available at that link |
| pdf-extract | MIT | read text PDF pull sheets |
| dxf | MIT | read DXF drawings |
| rust_xlsxwriter | MIT OR Apache-2.0 | write Excel exports |
| rusqlite | MIT | project files |
| zip | MIT | archives and tests |
| leptos | MIT | user interface |
| tauri | Apache-2.0 OR MIT | desktop shell |
| serde, serde_json, uuid, wasm-bindgen | MIT OR Apache-2.0 | data and glue |

Copyright notice kept for ledwalltool: Copyright (c) 2026 Sam Anderson, MIT License.

---

<div align="center">

**🎚️ Measure twice. Pull once. Explain everything.**

<sub>StageBay · ex-CablePath AV · codename <i>Waypoint</i> · made in Montréal 🍁</sub>

</div>
