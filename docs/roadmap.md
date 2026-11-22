# CablePath AV roadmap

- **Date:** 2026-11-07
- **Owner:** GIDEON (cloud project thread), for Mubeen
- **Status of this document:** PROPOSED. The phases and exit criteria come from
  `docs/av-cable-calculator-implementation-plan.md` §10. Item statuses come from the
  evidence listed below. Sequencing, milestone IDs and Phase 6 are GIDEON's proposal
  and need Mubeen's approval.
- **Evidence read:** `main` (108830f), draft PR #1 `feat/tauri-shell` (1d0069c), every file in
  `docs/handoffs/` on both branches (newest: `gideon-takeover-2026-11-01.md`,
  `coder-pr1-fixes-2026-11-01.md`, `critic-pr1-review-2026-11-01.md`,
  `tester-nsis-install-2026-11-01.md`), ADR-0001, ADR-0002, `docs/format-support-matrix.md`,
  `docs/model-registry.md`, project memory. Nothing was re-run for this roadmap: statuses
  repeat what the handoffs recorded, they are not new test results.

Status words: VERIFIED, PARTIALLY VERIFIED, UNVERIFIED, BLOCKED, FAILED, NOT RUN, PROPOSED,
AWAITING USER APPROVAL. "PROPOSED" on a deliverable means the work has not started.

## 1. Where the project is (2026-11-07)

| Area | Status | Evidence |
|---|---|---|
| Phase 0 discovery on synthetic data | PARTIALLY VERIFIED | Spike reads synthetic R12/R2018 DXF; format matrix written. No real drawing has been inspected. |
| CAD strategy (ADR-0001, DXF first) | AWAITING USER APPROVAL | ADR-0001 status is still "Proposed". |
| Desktop stack (ADR-0002, Tauri 2 + Leptos, Windows first) | VERIFIED (accepted) | Accepted 2026-10-24, amended 2026-10-25 by Mubeen. |
| Domain calculation core | VERIFIED | `crates/domain`: 26 golden + 3 unit tests; FORGE built it, CRITIC reviewed it (DT-007, DT-008). |
| First screen (Leptos) | VERIFIED | DT-012 build and headless render; DT-013 review fixed in DT-014. |
| Tauri 2 shell, Windows build | VERIFIED before the review fixes | 52 tests, exe + NSIS + MSI on the PC, 2026-11-01. |
| PR #1 review fixes (DT-017) | PARTIALLY VERIFIED | Coder's tests pass; GIDEON re-verification, fmt/clippy and a live window check are NOT RUN. |
| NSIS install / uninstall | PARTIALLY VERIFIED | Silent path passes on a build that predates the fixes. Interactive, MSI, no-network machine NOT RUN. |
| PR #1 merge | AWAITING USER APPROVAL | Draft, mergeable. Only Mubeen merges. |
| Project store, imports, route editor, exports | PROPOSED | Not started. |
| Real DXF import | BLOCKED | Needs an authorised, sanitised sample drawing from Mubeen. |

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
| M0.4 | ADR-0001 CAD strategy: DXF R2000+ first, DWG deferred | M0.2 | AWAITING USER APPROVAL | Status "Proposed"; NVIDIA review DT-006 folded in |
| M0.5 | ADR-0002 desktop stack | none | VERIFIED | Accepted and amended by Mubeen |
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
| M1.1 | Close PR #1: re-verify DT-017, fmt/clippy, live window check, decide M2 (2^53 sum cap), merge | M1.0a | AWAITING USER APPROVAL | Decision on M2 and the merge are Mubeen's |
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
| M5.7 | Code signing and install policy | Q4 | PROPOSED | Open question for Mubeen |
| M5.8 | Licence review of all bundled dependencies | M5.2 | PROPOSED | |
| M5.9 | v1.0 acceptance on an authorised representative project | all above, B1 | BLOCKED | |

### Phase 6: Team rollout (GIDEON proposal, beyond the plan)

Not in the implementation plan. Added because the tool is meant to standardise work across
TKNL technical directors. **Status: PROPOSED, AWAITING USER APPROVAL** before any work.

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
| G4 | Missing skills (using-superpowers, brainstorming, writing-plans, TDD, systematic-debugging, unslop) | BLOCKED in cloud | Not checked on the PC |
| G5 | Graphify graph for this repo | PROPOSED | PC only |
| G6 | nv.mjs `strong` alias points to the 30B model | AWAITING USER APPROVAL | Which mapping is intended |

## 5. Blockers and open questions

| ID | Item | Blocks | Owner |
|---|---|---|---|
| B1 | An authorised, sanitised sample drawing (DWG and its DXF export), plus a pull sheet and a historical list if possible | M0.6, M2.4, M5.9 | Mubeen |
| Q1 | Approve ADR-0001 (DXF first, DWG deferred) | M2.3 at full confidence | Mubeen |
| Q2 | Appetite for paid DWG (ODA / RealDWG) licensing | M0.8 | Mubeen |
| Q3 | Windows-only for v1? | M5 | Mubeen |
| Q4 | Install and code-signing policy at TKNL | M5.7 | Mubeen |
| Q5 | PR #1 finding M2: cap only `required_length` at 2^53 µm, or change the domain test | M1.1 | Mubeen |

## 6. Exact next step

Mubeen answers Q5 and reviews PR #1. GIDEON then re-verifies DT-017 on the PC (tests,
fmt/clippy, live window), and after the merge starts M1.2 (project store) on a new branch.

## 7. Diagrams

Generated from `docs/diagrams/generate.py` (SVG + PNG, French labels to match the sheet).
Statuses in the diagrams repeat the tables above.

1. `docs/diagrams/cablepath-diagram-1-architecture.png`: target architecture, layer by layer, built vs planned.
2. `docs/diagrams/cablepath-diagram-2-ordre-de-construction.png`: build order by phase, with the B1 sample-drawing line.
3. `docs/diagrams/cablepath-diagram-3-flux-de-donnees.png`: the nine-step pipeline from drawing to approved takeoff.
4. `docs/diagrams/cablepath-diagram-4-calcul-explicable.png`: how one length breaks down (synthetic R-001 fixture).
