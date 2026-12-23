# StageBay roadmap

- **Date:** 2026-11-07, status refreshed 2026-12-20 (section 0)
- **Owner:** GIDEON, for the project owner
- **Status of this document:** PROPOSED. The phases and exit criteria come from
  `docs/av-cable-calculator-implementation-plan.md` §10. Item statuses come from the
  evidence listed below. Sequencing, milestone IDs and Phase 6 are GIDEON's proposal
  and need the project owner's approval.
- **Evidence read:** `main` (108830f), draft PR #1 `feat/tauri-shell` (1d0069c), every file in
  `docs/handoffs/` on both branches (newest: `gideon-takeover-2026-11-01.md`,
  `coder-pr1-fixes-2026-11-01.md`, `critic-pr1-review-2026-11-01.md`,
  `tester-nsis-install-2026-11-01.md`), ADR-0001, ADR-0002, `docs/format-support-matrix.md`,
  `docs/model-registry.md`, project memory. Nothing was re-run for this roadmap: statuses
  repeat what the handoffs recorded, they are not new test results.

Status words: VERIFIED, PARTIALLY VERIFIED, UNVERIFIED, BLOCKED, FAILED, NOT RUN, PROPOSED,
AWAITING USER APPROVAL. "PROPOSED" on a deliverable means the work has not started.

## 0. Status refresh (2026-12-20)

- **Refreshed by:** GIDEON docs refresh (SCRIBE-style work; see `docs/handoffs/gideon-docs-refresh-2026-12-20.md`).
- **Evidence read:** `main` at a815e6e (merge of PR #100); every handoff in `docs/handoffs/` (read by three ORACLE runs and spot-checked by GIDEON); `docs/platforms.md`; `docs/roadmap/master-spec-2026-12-20.md`. Sections 1 to 7 below are the **2026-11-07 snapshot** and were left as written, so a stale row there is superseded by this section.
- **What this is not:** new test results. Counts are what each handoff recorded. The one fresh run is listed in the handoff.
- **Where the later work lives:** the platform modules and the wider scope are tracked in `docs/roadmap/master-spec-2026-12-20.md` (PROPOSED, awaiting the project owner's review), not here.

### 0.1 Milestone status now

| ID | Item | Status now | Evidence |
|---|---|---|---|
| M1.0a | DTO, Leptos UI, Tauri shell | VERIFIED on Linux | Many handoffs; real Tauri window driven on Linux with synthetic data. Windows run of the newest stages NOT RUN |
| M1.2 | Project store | PARTIALLY VERIFIED | Migrations 1 to 15 in `crates/project-store` (cloud tests, synthetic); backup before migrating. `gideon-project-store-2026-11-17.md` records M1.2 as PARTIALLY VERIFIED; later stages in `gideon-backups-2026-12-19.md` (also PARTIALLY VERIFIED) |
| M1.3 | Source registration (SHA-256, originals kept) | PARTIALLY VERIFIED | `gideon-m1-3-source-registration-2026-11-17.md`; the archive zip carries originals and a manifest (`gideon-archive-2026-12-19.md`) |
| M1.4 | Entities beyond routes | PARTIALLY VERIFIED | Cable library and signal-flow devices/links exist; no equipment/port model (master roadmap phase B) |
| M1.5, M1.6 | Immutable revisions, audit events, stale invalidation | PROPOSED | No frozen revision in the app (README, validation handoffs) |
| M1.7 | Backup and restore | PARTIALLY VERIFIED | Checked backup, restore as new project (`gideon-restore-2026-12-19.md`); real Tauri window NOT RUN; retention is manual only |
| M2.1 | CSV and XLSX pull sheets | VERIFIED (cloud, synthetic) | ADR-0005; mapping, links, reconciliation and manual-edit handoffs (2026-11-25 to 2026-11-28). Real client workbooks NOT RUN |
| M2.3 | DXF adapter and tracing | VERIFIED (cloud, synthetic) | Arcs, free points, calibration (2026-11-22); annotated DXF export `gideon-dxf-annotations-2026-12-19.md` (CAD viewer NOT RUN) |
| M2.4 | DXF acceptance on a real drawing | BLOCKED | B1 still open |
| M2.6 | PDF pull sheets | PARTIALLY VERIFIED | ADR-0006, experimental; only synthetic PDFs, scans refused |
| M0.8 | DWG spike | PARTIALLY VERIFIED | ADR-0008 and `gideon-dwg-spike-2026-12-19.md`: synthetic DWG only; real AutoCAD DWG NOT RUN; ship decision open |
| M3.2 | Route editing, shared runs | VERIFIED (cloud, synthetic) | `gideon-route-editing-2026-11-25.md`, `gideon-shared-runs-2026-11-25.md` |
| M3.3 | Rule editor | PARTIALLY VERIFIED | Slack percent with approval (ADR-0003); full rule editor not claimed |
| M3.5 | Calibration | PARTIALLY VERIFIED | Calibration tool for DXF drawings (`gideon-calibration-tool-2026-11-22.md`). PDF drawings are still planned |
| M4.1 | Editable cable list | VERIFIED (cloud, synthetic) | Takeoff manager: sort, group, bulk edits (`gideon-takeoff-*`) |
| M4.2 | Validation dispositions | PARTIALLY VERIFIED | Validation engine, takeoff badges, warning acceptances, export gating (`gideon-validation-*-2026-12-01.md`). No frozen revision yet |
| M4.3 | Approve a frozen revision | PROPOSED | Not built |
| M4.4 | Historical comparison | PROPOSED | Not built |
| M5.2 | Installers | PARTIALLY VERIFIED | NSIS/MSI built earlier in the development environment (`docs/platforms.md`); macOS `.app`/`.dmg` config NOT RUN |
| M5.3 | Clean offline machine install | NOT RUN | |
| M5.4 to M5.6 | CSV, XLSX, PDF export | PARTIALLY VERIFIED | In the project's units, synthetic data; XLSX opened in Excel earlier (`gideon-core-flow-2026-11-20.md`); exports of edited values NOT RUN |
| M5.7 | Code signing and notarisation | PROPOSED | Needs the project owner's approval; not done |
| M5.9, B1 | Real-project acceptance | BLOCKED | Needs an authorised, sanitised sample |
| Q3 | Windows only? | DECIDED differently | Windows first, macOS requested; CI jobs exist but run manually only (no paid minutes); macOS NOT RUN |
| Q1 | Approve ADR-0001 | AWAITING USER APPROVAL | Still "Proposed" |
| M6.x | Team rollout | PROPOSED | Unchanged |

### 0.2 Work that came after the 2026-11-07 plan

Not in the original milestones; each is partial and synthetic-only. Evidence is the handoff of the same name in `docs/handoffs/`.

| Area | What exists on `main` | Status |
|---|---|---|
| Revamp stages 1 to 7 | Measurement service (ADR-0004), units, calibration, library, pull-sheet links | VERIFIED (cloud) |
| Pull list (*liste de sortie*) | From gear inventory with shortage check, CSV | VERIFIED (cloud); device profiles not started |
| Command palette, shortcuts | 21 commands, configurable keys saved per computer | Palette VERIFIED (cloud); shortcuts PARTIALLY VERIFIED (real window NOT RUN) |
| Backups, restore, archive | Checked copies, restore as new project, zip with SHA-256 manifest (ADR-0007) | Archive VERIFIED on a Linux window; backups PARTIALLY VERIFIED |
| Labels | `crates/labels`, label rows from the takeoff, label-sheet PDF, export from the app | PARTIALLY VERIFIED; Avery sizes UNVERIFIED on paper |
| Signal flow | `crates/signalflow`, migration 14, findings in Validation, a screen | PARTIALLY VERIFIED; limits UNVERIFIED |
| Run of show and Live Mode | `crates/timing`, migration 15, Conduite card, Live Mode workspace | PARTIALLY VERIFIED; no cue triggering |
| Workspace shell | Restyle, ten workspaces, resizable panes, text size, explorer tree | UI tests only; screenshots NOT RUN for most |
| French and English | Selector and catalogue, slices 1 to 4a | PARTIALLY VERIFIED; export files stay French |
| Show playback | Planned | Native StageBay scope; no private external player dependency | NOT STARTED |
| LED wall and the rest of the master spec | Nothing | NOT STARTED; see the master roadmap |

### 0.3 Merged pull requests, 2026-11-29 to 2026-12-20 (#38 to #100)

Titles are the head-commit subjects of each merged branch. Numbers missing from the range (#42, #54, #56 to #58, #61, #91) were not found as merges in `main`'s history; they were not checked on GitHub, so their state is UNVERIFIED. Earlier PRs (#1 to #37) are covered by sections 1 to 7 and the older handoffs.

| PRs | Content |
|---|---|
| #38, #39, #41, #44, #45 | Pull sheet manual edits (9f), 9g handoff note, takeoff manager 10a, 10b, 10c |
| #40, #43 | README brought up to date, French README |
| #46, #47, #48 | Validation engine 12a, takeoff and export 12b, dispositions 12c |
| #49, #50, #51 | Pull list merge, command palette 11a, configurable shortcuts 11b |
| #52, #60, #62, #63, #64, #78, #83 | Integration plan, credits, StageBay rename and links, acadrust credit, honest platform status |
| #53, #55 | Project backups 13a and a handoff correction |
| #59, #92 | Merges of main into working branches |
| #65, #67, #68 | Labels from takeoff, label-sheet PDF, label UI |
| #66 | Stage 14 annotated DXF export |
| #69 to #73, #82, #87, #90 | UI spec, UI stages 1 to 4, restyle, shell bar, Cable Path panes |
| #74, #75, #79, #80, #84 | Signal flow core, store, validation, UI, cable pick |
| #76, #77 | DWG spike (ADR-0008) and DWG drawing name |
| #81 | Window title shows version, commit and date |
| #85, #86 | Timing core and store |
| #88 | Master functional spec status map and phased roadmap |
| #89, #97, #100 | Language selector slices 1, 3 and 4a |
| #93, #94, #95, #96 | Typography, pane resize, Live Mode workspace, saved layout |
| #98, #99 | Ten workspaces, explorer tree and bottom tabs |

## 1. Where the project is (2026-11-07 snapshot)

| Area | Status | Evidence |
|---|---|---|
| Phase 0 discovery on synthetic data | PARTIALLY VERIFIED | Spike reads synthetic R12/R2018 DXF; format matrix written. No real drawing has been inspected. |
| CAD strategy (ADR-0001, DXF first) | AWAITING USER APPROVAL | ADR-0001 status is still "Proposed". |
| Desktop stack (ADR-0002, Tauri 2 + Leptos, Windows first) | VERIFIED (accepted) | Accepted 2026-10-24, amended 2026-10-25 by the project owner. |
| Domain calculation core | VERIFIED | `crates/domain`: 26 golden + 3 unit tests; FORGE built it, CRITIC reviewed it (DT-007, DT-008). |
| First screen (Leptos) | VERIFIED | DT-012 build and headless render; DT-013 review fixed in DT-014. |
| Tauri 2 shell, Windows build | VERIFIED before the review fixes | 52 tests, exe + NSIS + MSI in the development environment, 2026-11-01. |
| PR #1 review fixes (DT-017) | PARTIALLY VERIFIED | Coder's tests pass; GIDEON re-verification, fmt/clippy and a live window check are NOT RUN. |
| NSIS install / uninstall | PARTIALLY VERIFIED | Silent path passes on a build that predates the fixes. Interactive, MSI, no-network machine NOT RUN. |
| PR #1 merge | AWAITING USER APPROVAL | Draft, mergeable. Only the project owner merges. |
| Project store, imports, route editor, exports | PROPOSED | Not started. |
| Real DXF import | BLOCKED | Needs an authorised, sanitised sample drawing from the project owner. |

## 2. Critical path

```text
M1.1 close PR #1 ──► M1.2 project store ──► M1.3 revisions + audit ──► M2.1 CSV/XLSX import
        │                                                               │
        └──► M5.1 offline build pins (parallel)                         ▼
                                                    M2.3 DXF import  ◄── BLOCKER B1 (sample drawing)
                                                              │
                                     M3 drawing review + route editor
                                                              │
                                       M4 editable takeoff + approval
                                                              │
                                    M5 exports + offline packaging ──► v1.0 acceptance
```

Work that does not need the sample (store, revisions, spreadsheet import, synthetic DXF
adapter, exports from synthetic data) goes first, so the blocker costs as little as possible.

## 3. Phases, milestones and deliverables

### Phase 0: Discovery and feasibility

Exit (plan §10): ADR for CAD strategy; supported/limited/manual format matrix; evidence that files stay local.
**Phase status: PARTIALLY VERIFIED** (synthetic only).

| ID | Deliverable | Depends on | Status | Evidence / note |
|---|---|---|---|---|
| M0.1 | Repo, CLAUDE.md contract, AGENTS.md, model registry, skills policy | none | VERIFIED | Bootstrap v2 reports; DT-003, DT-004 |
| M0.2 | CAD ingest spike (Rust `dxf` 0.6.2) on synthetic DXF | none | VERIFIED | `spikes/cad-ingest-spike`, 7/7 tests (DT-001) |
| M0.3 | Format support matrix | M0.2 | VERIFIED | `docs/format-support-matrix.md` (synthetic evidence only) |
| M0.4 | ADR-0001 CAD strategy: DXF R2000+ first, DWG deferred | M0.2 | AWAITING USER APPROVAL | Status "Proposed"; independent review folded in |
| M0.5 | ADR-0002 desktop stack | none | VERIFIED | Accepted and amended by the project owner |
| M0.6 | Inspect authorised real samples (DWG/DXF, PDF, pull sheets, a historical list) | B1 | BLOCKED | No authorised sample yet |
| M0.7 | Field glossary (tags, signals, connectors, layers, block attributes, stock lengths) | M0.6 | PROPOSED | Plan §14 step 2; unknowns stay marked unknown |
| M0.8 | DWG spike (ACadSharp sidecar) | M0.6, licensing answer Q2 | PROPOSED (deferred by ADR-0001) | |
| M0.9 | PDF calibration spike | M0.6 | PROPOSED | |

### Phase 1: Domain and project foundation

Exit: golden scenarios reproduce exact results; rule changes create revisions and stale affected calculations.
**Phase status: PARTIALLY VERIFIED** (first half done).

| ID | Deliverable | Depends on | Status | Evidence / note |
|---|---|---|---|---|
| M1.0 | Pure domain core: integer µm lengths, units, segments, slack/vertical/service-loop/allowance rules, stock selection, findings, provenance | M0.5 | VERIFIED | DT-007, DT-008; 29 tests |
| M1.0a | DTO crate, Leptos screen, Tauri shell on synthetic data | M1.0 | VERIFIED (Windows build) | DT-011..DT-014; 84d4ece CSP fix |
| M1.1 | Close PR #1: re-verify DT-017, fmt/clippy, live window check, decide M2 (2^53 sum cap), merge | M1.0a | AWAITING USER APPROVAL | Decision on M2 and the merge are the project owner's |
| M1.2 | Project store: SQLite + migrations, project folder layout, versioned save/load with nothing lost | M1.1 | PARTIALLY VERIFIED | Migration 5 workspace: save/reopen proven in tests + Linux Tauri E2E (PR #21, 2026-11-20) |
| M1.3 | Source registration: SHA-256 of originals, copy/link policy, originals never modified | M1.2 | PARTIALLY VERIFIED | Store + app layer, 12 tests (2026-11-17); Tauri command and UI panel not built; Windows run NOT RUN |
| M1.4 | Entities beyond routes: equipment, ports/signals, connections, cable specs, versioned cable catalog | M1.2 | PROPOSED | |
| M1.5 | Immutable takeoff revisions, audit events, ReviewChange history | M1.2 | PROPOSED | |
| M1.6 | Stale-result invalidation when geometry, units, connections or rules change | M1.5 | PROPOSED | Phase 1 exit criterion |
| M1.7 | Backup and restore of a project | M1.2 | PROPOSED | Also fixes the webview-data note from DT-016 |

### Phase 2: Import and mapping

Exit: representative local imports work; failures are visible; re-import creates a diff; originals are unchanged.
**Phase status: PROPOSED.**

| ID | Deliverable | Depends on | Status | Evidence / note |
|---|---|---|---|---|
| M2.1 | CSV/XLSX pull-sheet import: staging, column-mapping preview, raw values + cell refs | M1.3 | PARTIALLY VERIFIED | CSV pull sheet (comma/semicolon/tab, UTF-8/CP1252), mapping preview + diff (PR #21); XLSX sheet import not done |
| M2.2 | Re-import diff and transactional, repeatable import runs | M2.1, M1.5 | PROPOSED | |
| M2.3 | DXF adapter in the app (layers, blocks, attributes, polylines, `$INSUNITS`, handles) on synthetic fixtures | M0.4, M1.3 | PARTIALLY VERIFIED | `crates/cad` + plan view and path tracing in the browser demo (2026-11-17); Tauri import command, layer mapping not built; bulge arcs measured since 2026-11-22 |
| M2.4 | DXF acceptance on a real authorised drawing | M2.3, B1 | BLOCKED | |
| M2.5 | Layer/block/attribute mapping UI and exact-tag identity resolution (no fuzzy merge) | M2.3 | PROPOSED | |
| M2.6 | PDF pull sheets: text/table extraction with review; manual entry for scans | M2.1 | PROPOSED | OCR out of scope for v1 |
| M2.7 | Block transforms, nested blocks, paper space | M2.3 | PROPOSED | Flagged, not converted, today |

### Phase 3: Drawing review and route editor

Exit: users can create a route and explain every length contribution.
**Phase status: PROPOSED.**

| ID | Deliverable | Depends on | Status |
|---|---|---|---|
| M3.1 | Plan rendering with equipment and route overlays | M2.3 | PROPOSED |
| M3.2 | Waypoint/segment editing, endpoint assignment | M3.1 | PROPOSED |
| M3.3 | Rule editor: vertical transitions, slack, service loops, stock-length policy, with approver and date | M1.4 | PARTIALLY VERIFIED |
| M3.4 | Evidence viewer: segment ↔ drawing entity ↔ source file | M3.1 | PROPOSED |
| M3.5 | PDF calibration against a known dimension, residual shown | M0.9 | PROPOSED |

### Phase 4: Editable takeoff and approval

Exit: a user can resolve a project, approve a frozen revision and inspect its audit trail.
**Phase status: PROPOSED.**

| ID | Deliverable | Depends on | Status |
|---|---|---|---|
| M4.1 | Cable list: generate lines, edit, filter, sort, safe bulk actions | M1.4, M3.3 | PARTIALLY VERIFIED |
| M4.2 | Validation dispositions: errors block approval, warnings need a reason | M4.1 | PROPOSED |
| M4.3 | Approve a frozen revision; audit trail view | M1.5, M4.2 | PROPOSED |
| M4.4 | Historical list comparison (evidence only, never alters a length) | M2.1, M4.1 | PROPOSED |

### Phase 5: Export and offline packaging

Exit: a clean machine installs and opens a project without network; exports are usable and tied to an approved revision.
**Phase status: PARTIALLY VERIFIED** (installer silent path only).

| ID | Deliverable | Depends on | Status | Evidence / note |
|---|---|---|---|---|
| M5.1 | Offline build: pin wasm-bindgen 0.2.129 and wasm-opt 131 so trunk downloads nothing | none | PROPOSED | Takeover brief item 4 |
| M5.2 | NSIS/MSI installers with embedded WebView2 offline installer | M1.0a | PARTIALLY VERIFIED | DT-016 silent install/uninstall pass; MSI, interactive, WebView2 install NOT RUN |
| M5.3 | Clean, network-disabled machine install and launch | M5.2 | NOT RUN | |
| M5.4 | CSV export (stable headers, UTF-8) | M4.3 | PARTIALLY VERIFIED | crates/export CSV (PR #21); Excel open on PC NOT RUN |
| M5.5 | XLSX export (Cable List, Route Breakdown, Validation, Sources) | M4.3 | PARTIALLY VERIFIED | 5-sheet XLSX (PR #21); Excel open on PC NOT RUN |
| M5.6 | PDF export: cable list + route sheets, draft/approved label | M4.3, M3.1 | PARTIALLY VERIFIED | Letter landscape PDF with BROUILLON label (PR #21); Acrobat NOT RUN |
| M5.7 | Code signing and install policy | Q4 | PROPOSED | Open question for the project owner |
| M5.8 | Licence review of all bundled dependencies | M5.2 | PROPOSED | |
| M5.9 | v1.0 acceptance on an authorised representative project | all above, B1 | BLOCKED | |

### Phase 6: Team rollout (GIDEON proposal, beyond the plan)

Not in the implementation plan. Added because the tool is meant to standardise work across
venue technical directors. **Status: PROPOSED, AWAITING USER APPROVAL** before any work.

| ID | Deliverable | Depends on | Status |
|---|---|---|---|
| M6.1 | Shared, versioned rule and cable-catalog packs per venue (file-based, no server) | M3.3, M1.4 | PROPOSED |
| M6.2 | Pilot with a second technical director on one real show; collect findings | M5.9 | PROPOSED |
| M6.3 | Operator guide and install/update procedure | M5.3 | PROPOSED |

## 4. Governance and tooling track (runs alongside)

| ID | Item | Status | Note |
|---|---|---|---|
| G1 | Register CablePath on the Gideon board ("Open project") | AWAITING USER APPROVAL | User action |
| G2 | Update log in the Google Sheet | PARTIALLY VERIFIED | Rows 6-8 backfilled 2026-10-24; later work (domain core, Leptos, Tauri build, installer test) not yet logged |
| G3 | Vault lint failures outside CablePath notes | AWAITING USER APPROVAL | Takeover brief item 8 |
| G4 | Missing skills (using-superpowers, brainstorming, writing-plans, TDD, systematic-debugging, unslop) | BLOCKED in cloud | Not checked in the development environment |
| G5 | Graphify graph for this repo | PROPOSED | PC only |
| G6 | nv.mjs `strong` alias points to the 30B model | AWAITING USER APPROVAL | Which mapping is intended |

## 5. Blockers and open questions

| ID | Item | Blocks | Owner |
|---|---|---|---|
| B1 | An authorised, sanitised sample drawing (DWG and its DXF export), plus a pull sheet and a historical list if possible | M0.6, M2.4, M5.9 | the project owner |
| Q1 | Approve ADR-0001 (DXF first, DWG deferred) | M2.3 at full confidence | the project owner |
| Q2 | Appetite for paid DWG (ODA / RealDWG) licensing | M0.8 | the project owner |
| Q3 | Windows-only for v1? | M5 | the project owner |
| Q4 | Install and code-signing policy at venue operations | M5.7 | the project owner |
| Q5 | PR #1 finding M2: cap only `required_length` at 2^53 µm, or change the domain test | M1.1 | the project owner |

## 6. Exact next step

the project owner answers Q5 and reviews PR #1. GIDEON then re-verifies DT-017 in the development environment (tests,
fmt/clippy, live window), and after the merge starts M1.2 (project store) on a new branch.

## 7. Diagrams

Generated from `docs/diagrams/generate.py` (SVG + PNG, French labels to match the sheet).
Statuses in the diagrams repeat the tables above.

1. `docs/diagrams/cablepath-diagram-1-architecture.png`: target architecture, layer by layer, built vs planned.
2. `docs/diagrams/cablepath-diagram-2-ordre-de-construction.png`: build order by phase, with the B1 sample-drawing line.
3. `docs/diagrams/cablepath-diagram-3-flux-de-donnees.png`: the nine-step pipeline from drawing to approved takeoff.
4. `docs/diagrams/cablepath-diagram-4-calcul-explicable.png`: how one length breaks down (synthetic R-001 fixture).
