<div align="center">

# 🎛️ CablePath AV

### *Every metre of cable, explained.*

**Turn AV drawings and pull sheets into a cable takeoff you can actually defend:<br>
measured routes on the drawing, a clean cable list for the crew, and a receipt for every length.**

[![Rust](https://img.shields.io/badge/Rust-2024_edition-000000?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Leptos](https://img.shields.io/badge/UI-Leptos_0.8-EF3939?style=for-the-badge)](https://leptos.dev/)
[![Tauri](https://img.shields.io/badge/Shell-Tauri_2-24C8D8?style=for-the-badge&logo=tauri&logoColor=white)](https://tauri.app/)
[![WebAssembly](https://img.shields.io/badge/WASM-654FF0?style=for-the-badge&logo=webassembly&logoColor=white)](https://webassembly.org/)

[![Offline](https://img.shields.io/badge/runtime-100%25_offline-2EA44F?style=for-the-badge)](#-the-rules-we-dont-break)
[![No cloud](https://img.shields.io/badge/cloud_calls-zero-2EA44F?style=for-the-badge&logo=icloud&logoColor=white)](#-the-rules-we-dont-break)
[![Windows first](https://img.shields.io/badge/platform-Windows_first-0078D6?style=for-the-badge&logo=windows&logoColor=white)](docs/decisions/ADR-0002-desktop-stack.md)
[![Status](https://img.shields.io/badge/status-prototype_·_synthetic_data-F59E0B?style=for-the-badge)](#-where-we-are-right-now)

<sub>Built by an AV technical director at the Palais des congrès de Montréal, for crews who want a reason behind every number.</sub>

</div>

---

## 📑 Contents

- [🎬 The pitch](#-the-pitch)
- [🧾 A length with receipts](#-a-length-with-receipts)
- [🖥️ What it looks like today](#️-what-it-looks-like-today)
- [🧭 At a glance](#-at-a-glance)
- [🛠️ Features: shipped vs on the bench](#️-features-shipped-vs-on-the-bench)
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
**CablePath AV's answer is a breakdown:**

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

<sub>Numbers from the synthetic `R-001` fixture, the same one shown in the screenshot below.</sub>

Under the hood:

- 📏 **Lengths are integer micrometres**, not floats. No rounding drift, no `0.1 + 0.2` surprises.
- 🧮 **Units are explicit.** A drawing with no declared units does not get silently treated as millimetres.
- ✅ **Rules only count when approved.** A slack rule with no approver and date is excluded and flagged.
- 🧷 **Every contribution carries a source reference**, so a reviewer can walk back to the evidence.

---

## 🖥️ What it looks like today

The first screen, rendered from synthetic fixtures. Left: routes. Middle: the breakdown. Right: findings.

<table>
<tr>
<td width="50%" align="center"><b>✅ Resolved route</b></td>
<td width="50%" align="center"><b>🚨 Unresolved route</b></td>
</tr>
<tr>
<td><img src="docs/screens/ui-resolved.png" alt="Resolved route R-001: segments, vertical rise and slack add to 25.9 m, 30 m stock selected"></td>
<td><img src="docs/screens/ui-unresolved.png" alt="Unresolved route R-002: a spline segment cannot be measured, so the length stays UNRESOLVED with a blocking finding"></td>
</tr>
<tr>
<td>Two measured segments, an approved vertical rise and slack. Stock picked from the catalogue. No findings.</td>
<td>A spline segment can't be measured yet, so the app refuses to invent a number. An unapproved rule is excluded with a warning.</td>
</tr>
</table>

---

## 🧭 At a glance

| | |
|---|---|
| 🎯 **What** | Local-first desktop app for AV cable route takeoffs and cable lists |
| 👷 **Who** | AV system designers, technical directors, production crew, and whoever signs off the takeoff |
| 📥 **Inputs** *(planned)* | DWG/DXF drawings, PDF drawings, pull sheets in CSV, Excel or PDF |
| 📤 **Outputs** *(planned)* | Reviewed cable list + route takeoff, exported to CSV, XLSX and PDF |
| 🦀 **Stack** | Rust everywhere: pure domain crate, Leptos UI compiled to WASM, Tauri 2 desktop shell |
| 🔌 **Network** | None at runtime. No hosted AI, no telemetry, no account, no API keys |
| 🧪 **Data in this repo** | Synthetic fixtures only. Real client drawings never go in git |

---

## 🛠️ Features: shipped vs on the bench

Honest labels only. If it's not built and tested, it says so.

| | Feature | Status |
|---|---|---|
| 🧮 | Deterministic calculation core: segments, vertical transitions, slack, service loops, allowances | ✅ Built · 33 tests |
| 📦 | Stock-length selection from a versioned catalogue | ✅ Built |
| 🚩 | Findings (errors block, warnings explain), unresolved lengths stay unresolved | ✅ Built |
| 🧷 | Provenance on every contribution (source ref, rule ID, catalogue revision) | ✅ Built |
| 🖥️ | Leptos calculation screen (routes · breakdown · findings) + project toolbar | ✅ Built · 28 render tests |
| 📐 | DXF reading spike: polylines, bulge arcs, 3D lines, `$INSUNITS` | ✅ Spike on synthetic DXF |
| 🪟 | Tauri 2 Windows shell with NSIS/MSI installers | ✅ Built · installers on synthetic data |
| 💾 | Project store: SQLite, migrations, save/load, New/Open/Save in the app | 🟡 First increments built · hardening in progress |
| 🕰️ | Immutable takeoff revisions + audit trail of every override | 📋 Planned |
| 📊 | CSV/XLSX pull-sheet import with column mapping and re-import diff | 📋 Planned |
| 🗺️ | DXF import in the app, layer/block/attribute mapping | 📋 Planned |
| 🔒 | DXF acceptance on a real drawing | ⛔ Blocked: needs an authorised, sanitised sample |
| ✏️ | Drawing review + route editor (waypoints, endpoints, evidence viewer) | 📋 Planned |
| 📝 | Editable cable list, approval of a frozen revision | 📋 Planned |
| 📈 | Historical list comparison (evidence only, never changes a length) | 📋 Planned |
| 📤 | Exports: CSV, XLSX, PDF (draft vs approved labels) | 📋 Planned |
| 🏟️ | Shared rule and catalogue packs per venue for multi-TD teams | 💡 Proposed |

---

## 🧱 Architecture

Clean layers, one direction of dependency. The maths never knows a UI, a database or a file format exists.

```mermaid
flowchart LR
    subgraph Inputs["📥 Inputs"]
        DXF["DWG / DXF"]
        PDF["PDF drawings"]
        PULL["Pull sheets<br/>CSV · XLSX · PDF"]
    end

    subgraph Adapters["🔌 Adapters"]
        IMP["Import adapters<br/>staged · diffed · reviewed"]
        EXP["Export adapters<br/>CSV · XLSX · PDF"]
        DB[("SQLite<br/>project store")]
    end

    subgraph Core["🧠 Core"]
        DOM["crates/domain<br/>pure calculation"]
        DTO["crates/app-dto<br/>UI contract"]
    end

    subgraph Desktop["🖥️ Desktop"]
        UI["apps/desktop-ui<br/>Leptos → WASM"]
        SHELL["Tauri 2 shell"]
    end

    DXF --> IMP
    PDF --> IMP
    PULL --> IMP
    IMP --> DB
    DB --> DOM
    DOM --> DTO --> UI --> SHELL
    DOM --> EXP

    classDef built fill:#14532d,stroke:#22c55e,color:#fff
    classDef review fill:#1e3a8a,stroke:#60a5fa,color:#fff
    classDef planned fill:#3f3f46,stroke:#a1a1aa,color:#fff,stroke-dasharray: 5 5
    class DOM,DTO,UI,SHELL,DB built
    class DXF,PDF,PULL,IMP,EXP planned
```

<sub>🟩 built · ⬜ dashed = planned</sub>

Why this stack? It's all in [ADR-0002](docs/decisions/ADR-0002-desktop-stack.md): a small installer,
a Rust core that reuses the proven DXF spike, and UI types shared with the core (`app-dto`) so the screen
can't drift from the maths. CAD strategy
(DXF R2000+ first, direct DWG deferred) lives in [ADR-0001](docs/decisions/ADR-0001-cad-ingestion.md).

---

## 📜 The rules we don't break

These are the non-negotiables. They're in [`CLAUDE.md`](CLAUDE.md) and enforced in review.

| | Rule |
|---|---|
| 🛜 | **Runs offline.** No hosted AI, cloud service, paid API, telemetry or required network call. Ever. |
| 🎲 | **No guessing.** Missing evidence stays `UNRESOLVED`. A length is never invented or silently filled. |
| 🧾 | **Every result is traceable:** units, method, sources, rule and catalogue versions, engine version, override history. |
| ✍️ | **Humans review before approval.** Editable takeoff, then a frozen revision, then export. |
| 🗄️ | **Originals are sacred.** Raw parsed values kept; imports are staged, transactional, repeatable, and diffed. |
| 📚 | **History is evidence, not a model.** Past cable lists can be compared, never used to quietly change lengths. |
| 🧱 | **Pure domain.** Calculations don't depend on UI, persistence or parsers. Formats live behind adapters. |

---

## 📍 Where we are right now

> **TL;DR:** the brain works, the face works, the body works, and the memory is arriving.

- 🧠 **Calculation core:** done and reviewed. 30 golden scenarios + 3 unit tests. Every length is exact: sums above 2^53 µm are refused, never rounded.
- 🎨 **First screen in Leptos:** done. The React prototype was retired in favour of all-Rust.
- 🪟 **Tauri 2 Windows build:** exe, NSIS and MSI built on Windows; the silent install/uninstall
  path passed.
- 💾 **Project store:** a versioned SQLite project folder (`*.cablepath`) with New, Open and Save demo
  in the app, checked end to end in the real window. Review hardening is in progress, then revisions
  and the audit trail.
- ⛔ **Blocker:** real DXF import needs one authorised, sanitised sample drawing. Everything that
  doesn't need it goes first.

Everything here runs on **synthetic data**. No real venue or client drawing has been imported yet,
and we don't claim support for anything we haven't demonstrated.

---

## 🗺️ Roadmap

```text
 Phase 0  Discovery ............... 🟡 done on synthetic data
 Phase 1  Domain + project store .. 🟡 core done · store in progress
 Phase 2  Import + mapping ........ ⚪ planned (real DXF blocked on a sample)
 Phase 3  Drawing + route editor .. ⚪ planned
 Phase 4  Editable takeoff ........ ⚪ planned
 Phase 5  Export + offline install  🟡 installer silent path only
 Phase 6  Team rollout ............ 💡 proposed
```

The full milestone-by-milestone plan, with dependencies, evidence and blockers, is in
[`docs/roadmap.md`](docs/roadmap.md). The original plan is
[`docs/av-cable-calculator-implementation-plan.md`](docs/av-cable-calculator-implementation-plan.md).

---

## 🚀 Build it yourself

**You'll need:** Rust 1.97+ (2024 edition). For the UI build, also
[`trunk`](https://trunkrs.dev/) 0.22 and the `wasm32-unknown-unknown` target.

```sh
# 🧪 Run the test suite (domain, DTOs, app core, project store, UI render tests).
# The Tauri crate embeds apps/desktop-ui/dist, which a clean clone doesn't have yet.
cargo test --workspace --exclude cablepath-desktop-tauri

# 🎨 Build the Leptos UI to WASM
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
# 🪟 Build the desktop app and its NSIS/MSI installers (needs tauri-cli 2;
# beforeBuildCommand runs trunk with the tauri feature first)
cargo install tauri-cli --locked --version "^2"
cd apps/desktop-tauri
cargo tauri build
```

In VS Code, `.vscode/tasks.json` has these as one-click tasks.

---

## 🗂️ Repo map

```text
CablePath-AV/
├─ 🧠 crates/domain/            pure, deterministic length calculation
├─ 🔗 crates/app-dto/           the contract between core and UI
├─ ⚙️ crates/app-core/          application layer: project sources, no I/O in the maths
├─ 💾 crates/project-store/     versioned SQLite project folder (*.cablepath)
├─ 🖥️ apps/desktop-ui/          Leptos screen (CSR → WASM) + render tests
├─ 🪟 apps/desktop-tauri/       Tauri 2 shell, commands, installers
├─ 📐 spikes/cad-ingest-spike/  throwaway offline DXF reader (Phase 0)
├─ 🧪 fixtures/synthetic/       fabricated drawings with hand-checked answers
├─ 📚 docs/
│  ├─ cablepath-av-claude-code-starter-brief.md   product brief (source of truth)
│  ├─ av-cable-calculator-implementation-plan.md  implementation plan
│  ├─ decisions/                ADRs
│  ├─ handoffs/                 every worker's status report
│  ├─ format-support-matrix.md  what we can read, and how sure we are
│  └─ screens/                  screenshots in this README
└─ 🛠️ scripts/                  dev-time helpers (never shipped)
```

---

## 🤖 How it's built

CablePath AV is built with an AI-assisted crew, under a strict contract:

- **GIDEON** (lead orchestrator) plans, verifies and integrates.
- **FORGE** implements against golden tests GIDEON writes first.
- **CRITIC** reviews read-only and files findings.
- Every worker leaves a handoff in [`docs/handoffs/`](docs/handoffs/), and every claim carries a status:
  `VERIFIED`, `PARTIALLY VERIFIED`, `NOT RUN`, `BLOCKED`…

AI helps **write** the code. It is **never** a runtime dependency of the app you install.
Roles are in [`AGENTS.md`](AGENTS.md), models in [`docs/model-registry.md`](docs/model-registry.md).

---

## ❓ FAQ

<details>
<summary><b>Will it guess a length if the drawing is incomplete?</b></summary>
<br>
No. That's the point. An unmeasurable segment (a spline today, a missing waypoint tomorrow) makes the
whole route <code>UNRESOLVED</code>, with a finding that says exactly why. Approval is blocked until a
person resolves it.
</details>

<details>
<summary><b>Does it read DWG?</b></summary>
<br>
Not directly, not yet. The plan is DXF (R2000+) first, exported from your CAD tool. Direct DWG is
deferred until the licensing question is answered. See <a href="docs/decisions/ADR-0001-cad-ingestion.md">ADR-0001</a>.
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
and help you write an explicit rule, but nothing silently adjusts a calculated length.
</details>

<details>
<summary><b>Mac or Linux?</b></summary>
<br>
Windows first. The stack (Rust + Tauri 2) is cross-platform, but nothing else has been tested, so we
don't claim it.
</details>

---

<div align="center">

**🎚️ Measure twice. Pull once. Explain everything.**

<sub>CablePath AV · codename <i>Waypoint</i> · made in Montréal 🍁</sub>

</div>
