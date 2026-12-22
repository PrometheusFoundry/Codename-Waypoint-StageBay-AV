<div align="center">

<img src="assets/brand/stagebay-readme-banner.svg" width="100%" alt="StageBay — AV production engineering">

<h1>StageBay</h1>

<p><strong>Plan the system. Measure the routes. Make the work explainable.</strong></p>

<p>
  A local-first desktop workspace for audiovisual production engineering.
  Built around drawing-based cable takeoff, with connected tools for planning,
  validation, production data, and show workflows.
</p>

[![Rust](https://img.shields.io/badge/Rust-2024%20Edition-111827?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Tauri](https://img.shields.io/badge/Tauri-2-24C8D8?style=for-the-badge&logo=tauri&logoColor=111827)](https://tauri.app/)
[![Leptos](https://img.shields.io/badge/Leptos-0.8-EF3939?style=for-the-badge)](https://leptos.dev/)
[![SQLite](https://img.shields.io/badge/SQLite-local%20storage-003B57?style=for-the-badge&logo=sqlite&logoColor=white)](https://sqlite.org/)
[![Status](https://img.shields.io/badge/status-active%20development-55D6BE?style=for-the-badge)](#project-status)

**English** · [Français](docs/readme/README.fr.md)

[Overview](#what-is-stagebay) · [Screenshots](#inside-stagebay) · [Capabilities](#capabilities) · [Architecture](#architecture) · [Build](#build-from-source) · [Roadmap](#project-status)

</div>

---

## What is StageBay?

StageBay is an AV production engineering application designed around the work that happens before a show: understanding the drawings, planning signal and cable paths, reconciling equipment information, and producing documentation that a crew can actually use.

Its foundation is **CablePath**, a drawing-based cable takeoff workflow. Routes are measured from drawing geometry, cable requirements are reconciled against pull sheets and stock, and results remain reviewable instead of disappearing into a black-box calculation.

The wider application is being developed as a set of focused modules around a shared project. The goal is not to bolt unrelated utilities together. It is to give technical teams one coherent place to prepare, inspect, and communicate production information.

### Design priorities

- **Measured, not guessed.** A missing unit, unsupported entity, or incomplete route stays visible as unresolved.
- **Evidence travels with the result.** Sources, units, calculation rules, and review decisions should be inspectable.
- **One project, connected workflows.** Drawings, routes, inventory, validation, and production records share project context.
- **Local-first operation.** Project data stays on the machine. No hosted account or cloud service is required to use the core workflows.
- **Human review stays in charge.** Imports are staged, changes are visible, and consequential network output is opt-in.

---

## Inside StageBay

The screenshots below use synthetic project data.

<div align="center">

<img src="docs/screenshots/plan-workspace-synthetic.png" width="49%" alt="StageBay plan workspace with a synthetic drawing">
<img src="docs/screenshots/plan-tracing-synthetic.png" width="49%" alt="StageBay drawing with measured cable route tracing">

<img src="docs/screenshots/pullsheet-review-synthetic.png" width="49%" alt="StageBay pull sheet import and review">
<img src="docs/screenshots/takeoff-reconciliation-synthetic.png" width="49%" alt="StageBay cable takeoff reconciliation">

</div>

---

## Capabilities

StageBay is under active development. The status labels below are intentionally conservative.

| Area | What it does | Status |
|---|---|---|
| **Cable takeoff** | Drawing-based route measurement, cable assignments, shared runs, department paths, multi-drawing projects, takeoff lists | **Core workflow** |
| **Drawing workspace** | DXF import, unit confirmation, calibration, route tracing, geometry inspection, annotated DXF export | **Implemented on synthetic fixtures** |
| **DWG viewing** | DWG reading and large-drawing viewer work | **In validation** |
| **Pull sheets** | CSV, spreadsheet and text-PDF reading, column mapping, staged review, reconciliation and manual corrections | **Core formats implemented; PDF experimental** |
| **Cable library & stock** | Cable definitions, CSV library exchange, rental-stock import and standard-length selection | **Implemented** |
| **Validation** | Findings, unresolved values, review dispositions and export checks | **Implemented; approval revisions remain planned** |
| **Project safety** | SQLite project storage, migrations, backups, archive and restore-as-new-project | **Implemented in stages** |
| **Exports** | CSV, XLSX, PDF and annotated DXF for supported workflows | **Implemented; format-specific limits apply** |
| **Cable labels** | Label data derived from takeoff rows and PDF sheet output | **Partial; physical print alignment not verified** |
| **Signal flow** | Device and connection records with configurable cable-length findings | **Partial; no full port/rack canvas yet** |
| **LED wall planning** | Wall data, processor settings, inspector, import and CSV planning exports | **Partial; design and drawing tools remain in progress** |
| **Run of show & Live** | Schedule data, cue workflow, Live workspace and show-control foundations | **Partial; real hardware validation pending** |
| **Production records** | Project departments, records, change notices and reporting foundations | **Partial; some workflows are not yet wired end to end** |
| **GDTF / MVR** | Initial readers for fixture and venue-description formats | **Experimental; real-world files not yet validated** |

### The CablePath workflow

<div align="center">

<strong>DRAWING</strong> &nbsp; → &nbsp; <strong>MEASURE</strong> &nbsp; → &nbsp; <strong>RECONCILE</strong> &nbsp; → &nbsp; <strong>VALIDATE</strong> &nbsp; → &nbsp; <strong>EXPORT</strong>

</div>

1. **Bring in the source.** Open a supported drawing and import the relevant pull sheet or stock list.
2. **Establish the geometry.** Confirm units, calibrate the drawing where needed, and trace the actual cable path.
3. **Build the takeoff.** Assign cable types, group routes, apply explicit allowances, and reconcile against source lists.
4. **Review the findings.** Inspect unresolved routes, missing assignments, discrepancies, and manual changes.
5. **Produce the paperwork.** Export the reviewed takeoff in the supported formats.

A calculated length is not a guess. It is derived from measured geometry and explicit rules. When the source does not support a defensible result, StageBay should say so.

---

## Architecture

StageBay keeps the calculation engine separate from the user interface, storage, and file-format adapters. That makes the core easier to test and prevents drawing or spreadsheet parsing details from becoming hidden calculation rules.

~~~mermaid
flowchart TB
    subgraph Sources["INPUTS"]
        CAD["DXF / DWG drawings"]
        SHEETS["Pull sheets"]
        STOCK["Cable libraries / stock"]
        PROJECT["Project data"]
    end

    subgraph Adapters["LOCAL ADAPTERS"]
        CADIN["Drawing & geometry"]
        PULLIN["CSV / XLSX / ODS / text PDF"]
        INVENTORY["Inventory import"]
        EXPORT["CSV / XLSX / PDF / DXF"]
    end

    subgraph Core["APPLICATION CORE"]
        APP["Use cases & project workflows"]
        DOMAIN["Deterministic measurement engine"]
        VALIDATION["Validation & reconciliation"]
        STORE[("SQLite project store")]
    end

    subgraph Desktop["DESKTOP APPLICATION"]
        UI["Leptos UI · WebAssembly"]
        TAURI["Tauri 2 shell"]
    end

    CAD --> CADIN
    SHEETS --> PULLIN
    STOCK --> INVENTORY
    PROJECT --> STORE
    CADIN --> APP
    PULLIN --> APP
    INVENTORY --> APP
    APP --> DOMAIN
    APP --> VALIDATION
    APP <--> STORE
    APP --> EXPORT
    DOMAIN --> APP
    VALIDATION --> APP
    APP <--> UI
    UI <--> TAURI

    classDef source fill:#172638,stroke:#557286,color:#edf6fa
    classDef adapter fill:#12333d,stroke:#55d6be,color:#edf6fa
    classDef core fill:#182b3b,stroke:#67cbd4,color:#edf6fa
    classDef desktop fill:#302719,stroke:#f5ad55,color:#fff3e3
    class CAD,SHEETS,STOCK,PROJECT source
    class CADIN,PULLIN,INVENTORY,EXPORT adapter
    class APP,DOMAIN,VALIDATION,STORE core
    class UI,TAURI desktop
~~~

### Technology

| Layer | Technology |
|---|---|
| Core and application logic | Rust, 2024 edition |
| Desktop shell | Tauri 2 |
| User interface | Leptos 0.8, compiled to WebAssembly |
| Project storage | SQLite |
| Drawing and geometry | Rust CAD adapters and a dedicated view layer |
| Data exchange | CSV, XLSX, PDF and DXF adapters |

---

## Engineering principles

| Principle | What it means in StageBay |
|---|---|
| **No invented measurements** | Unsupported geometry or missing source information produces an unresolved result. |
| **Explicit units** | Drawing units and project units are confirmed and carried through calculations. |
| **Traceable calculations** | Measured segments and applied rules remain distinguishable. |
| **Staged imports** | Imported data is previewed and reconciled before it changes the project. |
| **Preserve source information** | Original values and source context are not silently replaced by normalized edits. |
| **Deterministic core** | The calculation engine is independent of UI, storage, and file parsers. |
| **Local control** | Network output is optional, local-network scoped, and disabled by default at startup. |
| **Honest status** | Tested, partial, experimental, blocked, and unverified work are labelled separately. |

---

## Project status

**Active development.** The cable takeoff workflow is the foundation. The broader AV workspace is being built incrementally, and not every module is production-ready.

### Known limits

- **Synthetic fixtures remain the main automated acceptance data.** No customer drawings or pull sheets are committed to the repository.
- **DXF tracing is the established drawing workflow.** DWG reading and large-drawing viewing are being validated; the newest viewer work still needs a complete Windows desktop acceptance run.
- **PDF drawing import is not implemented.** Text-based PDF pull-sheet reading is experimental; scanned PDFs are not supported.
- **Labels need print validation.** The generated sheet layout has not yet been verified against physical label stock.
- **Signal flow is not a full system-design canvas.** Port-level modelling, rack elevations, and drag-and-drop design remain future work.
- **LED wall planning is incomplete.** Several geometry, mapping, label, and drawing capabilities remain in development.
- **Show-control protocols need hardware testing.** Local Art-Net, sACN, and OSC foundations exist, but packet behavior has not been validated against real devices.
- **Platform validation is uneven.** Windows is the primary target; the latest stages still need a full Windows acceptance pass. macOS has not been validated.

For format-level detail, see the [format support matrix](docs/format-support-matrix.md). Platform evidence and outstanding checks are tracked in [platform notes](docs/platforms.md).

### Current direction

1. Complete and validate the drawing-to-takeoff workflow on authorised, sanitised real-world samples.
2. Strengthen multi-drawing projects, review, and approval history.
3. Connect the production modules through a consistent project model.
4. Validate the desktop experience on the target operating system and real equipment where applicable.

The roadmap is deliberately evidence-led. A module appearing in the interface does not mean its full feature set is complete.

---

## Build from source

### Prerequisites

- Rust stable toolchain (2024 edition)
- <code>wasm32-unknown-unknown</code> target for the WebAssembly UI
- [Trunk 0.22](https://trunkrs.dev/) for building the Leptos frontend
- [Tauri CLI 2](https://tauri.app/) for desktop packaging
- Platform build dependencies required by Tauri

### Run the checks

From the repository root:

~~~bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --no-fail-fast
~~~

### Run the browser demo

The default UI feature is a browser demo that uses synthetic sample data.

~~~bash
rustup target add wasm32-unknown-unknown
cargo install trunk --locked --version 0.22.0

cd apps/desktop-ui
trunk serve
~~~

### Build the desktop application

~~~bash
rustup target add wasm32-unknown-unknown
cargo install trunk --locked --version 0.22.0
cargo install tauri-cli --locked --version "^2"

cd apps/desktop-ui
trunk build --release --no-default-features --features tauri --config Trunk.toml

cd ../desktop-tauri
cargo tauri build
~~~

The desktop build uses the Tauri-backed application interface rather than the synthetic browser-demo fixtures. Platform-specific packaging and signing still require their own validation.

---

## Repository map

~~~text
StageBay/
├── apps/
│   ├── desktop-ui/          Leptos interface and WebAssembly frontend
│   └── desktop-tauri/       Tauri desktop shell
├── crates/
│   ├── domain/              Deterministic measurement and unit logic
│   ├── cad/                 Drawing ingestion and CAD geometry
│   ├── view/                Drawing view and rendering support
│   ├── app-dto/             Shared application/UI data contracts
│   ├── app-core/            Project workflows and use cases
│   ├── project-store/       SQLite storage and migrations
│   ├── pullsheet/           Pull-sheet readers and reconciliation inputs
│   ├── inventory/           Cable libraries and stock data
│   ├── export/              Project and takeoff exports
│   ├── labels/              Cable label models and output
│   ├── signalflow/          Signal-flow data and validation
│   ├── ledwall/             LED wall planning model
│   ├── timing/              Run-of-show timing
│   ├── showctl/             Cue and local show-control foundations
│   ├── showfile/            Production records and project structure
│   ├── gdtf/                GDTF reader
│   └── mvr/                 MVR reader
├── fixtures/
│   └── synthetic/           Fabricated test drawings and source data
├── docs/
│   ├── decisions/           Architecture decision records
│   ├── handoffs/            Implementation and verification notes
│   ├── screenshots/         Synthetic application screenshots
│   ├── format-support-matrix.md
│   └── platforms.md
└── assets/
    └── brand/               StageBay identity assets
~~~

---

## Data, privacy & network behavior

StageBay is designed to run locally:

- Project data is stored in local project files and SQLite.
- Core workflows do not require a hosted account, cloud backend, or AI service.
- The application does not need to upload drawings or pull sheets to a remote service.
- Optional show-control output uses the local network and is disabled by default at startup.
- Test fixtures are synthetic. Real project files should only be used when authorised and should not be committed.

This is an engineering direction, not a claim that every module or platform has completed security and release acceptance.

---

## Technical documentation

- [CAD ingestion decision](docs/decisions/ADR-0001-cad-ingestion.md)
- [Desktop architecture decision](docs/decisions/ADR-0002-desktop-stack.md)
- [Project archive decision](docs/decisions/ADR-0007-project-archive.md)
- [Format support matrix](docs/format-support-matrix.md)
- [Platform validation notes](docs/platforms.md)
- [Third-party notices](docs/third-party/pygdtf-NOTICE.md)

---

## Licensing

A repository-wide project licence has not yet been added. Do not assume that the StageBay source is available for unrestricted reuse or redistribution. Third-party dependencies and imported reference formats retain their own licence terms; see the dependency manifests and [third-party notices](docs/third-party/pygdtf-NOTICE.md).

---

<div align="center">

**Measure the route. Explain the result. Give the crew something they can trust.**

<sub>StageBay · AV production engineering · PrometheusFoundry</sub>

</div>
