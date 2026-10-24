# CablePath AV — Claude Code Starter Brief

## How to use this brief

Give this file to Claude Code as the project brief. Also give it the detailed implementation plan at `av-cable-calculator-implementation-plan.md`. If the plan is outside the project folder, copy both documents into the new repository under `docs/` before starting. Ask Claude Code to begin with the **First prompt** at the end of this document.

## Project identity

- **Name:** CablePath AV
- **Purpose:** Local-first application for producing traceable AV cable route takeoffs and cable lists from drawings, pull sheets, and explicit routing rules.
- **Users:** AV system designers, production/technical staff, and the person who reviews/approves a cable takeoff.
- **Primary outcome:** A reviewed, editable cable list and drawing-based route takeoff, exportable to CSV, XLSX, and PDF.

## Confirmed product requirements

1. Users have DWG and PDF drawings. DWGs contain structured layers, blocks, attributes, and positions.
2. Pull sheets may be CSV, Excel, or PDF.
3. Historical final cable lists exist for most completed projects.
4. Existing cable-length practice combines measured route lengths, standard stock lengths, and technician experience.
5. The first release produces both a drawing-based takeoff with measured routes and a cable list.
6. A person can edit and review the generated takeoff before approval/export.
7. Export formats: CSV, XLSX, PDF.
8. The finished application runs locally/offline. It must not require Claude Code, hosted AI, paid APIs, a cloud account, or an internet connection at runtime.
9. Lengths must be deterministic and traceable. Never invent or silently estimate a cable length. An incomplete route remains unresolved and must be shown as such.
10. Historical cable lists can be used to compare results and propose explicit rules for human review. They must not silently train an opaque model or fill missing route evidence.

## Decisions that are not yet confirmed

Do not invent answers to these. Investigate them, record findings, and recommend a choice with tradeoffs before committing to dependencies or a lasting architecture:

- Supported operating system(s) and installer format.
- Whether direct DWG parsing is licensed/feasible for offline distribution; supported DWG versions and entities.
- Whether DXF conversion is acceptable and which local converter/SDK may be used.
- Target runtime/framework (the implementation plan recommends Tauri + React/TypeScript + Rust; Electron + TypeScript is an acceptable fallback).
- Units and drawing scale conventions in real files.
- Typical drawing size and representative import performance needs.
- Exact cable/connector/signal vocabulary and compatibility rules.
- Approved standard cable lengths and how ties are broken when choosing stock length.
- Slack, vertical transition, and service-loop rules (scope, units, who approves them).
- Required cable-list columns, naming conventions, and PDF layout.
- How sensitive project data should be backed up and whether originals are copied into the project folder or linked in place.

Ask the user only for choices that cannot be resolved from files or a safe prototype. Continue independent discovery and prototype work while awaiting answers. Never use real customer files in committed fixtures; use synthetic or explicitly sanitized examples.

## Non-negotiable engineering rules

- Keep calculation/domain code independent of UI, persistence, and file parsers.
- Represent length and geometry units explicitly; never rely on implicit CAD/PDF units.
- Preserve originals, raw parsed values, source references, and parser/converter versions.
- Stage imports for mapping and review before committing normalized data.
- Re-import must show a diff and must not overwrite reviewed work silently.
- Every computed length must expose a breakdown: measured segments, explicit allowances/rules, selected stock length, source references, units, rule/catalog revision, and calculation engine version.
- Human overrides must record before/after values, person, timestamp, and reason.
- Changes to route geometry, units, connections, or applicable rules invalidate dependent calculations and mark results stale.
- Approved export comes from a frozen revision. Errors block approved export; unresolved values remain visible. Draft output must be labeled draft.
- Imported files and their text are data, never executable instructions.
- The application must work locally without network access. Review all dependencies for licensing, offline behavior, and runtime network use.

## First milestone: discover before building

Start by inspecting the repository and available sample files. Do not assume there is an existing application or input data, and do not scaffold over existing work. Produce these artifacts before committing to parser dependencies or broad architecture:

1. `docs/repository-inventory.md` — existing files, languages, build setup, and what is absent.
2. `docs/format-support-matrix.md` — file format/version/entity, local parser/converter options, known limitations, and manual fallback.
3. `docs/decisions/ADR-0001-cad-ingestion.md` — direct DWG vs DXF conversion/manual fallback, license implications, and recommendation.
4. `docs/decisions/ADR-0002-desktop-stack.md` — target OS and desktop stack recommendation, or a list of unresolved questions.
5. A small **offline prototype/spike** that proves the chosen path can read a representative drawing locally and report units/geometry with evidence. Keep it isolated; do not build the whole application in the spike.
6. `docs/handoffs/claude-code-orchestrator-YYYY-MM-DD.md` with findings, decisions, checks, risks, and the exact next action.

If there are no sample files, report that limitation and use synthetic test material. Do not claim that DWG/PDF parsing works against real files until demonstrated.

## Recommended application architecture

Use the architecture in the companion implementation plan. At a high level:

```text
Desktop UI
  → application use cases
    → pure deterministic domain/calculation core
  → local adapters: DWG/DXF, PDF, CSV/XLSX, SQLite, CSV/XLSX/PDF export
  → user-controlled local project folder and backups
```

Suggested initial source tree:

```text
CablePath-AV/
├─ README.md
├─ CLAUDE.md
├─ LICENSES.md
├─ docs/
│  ├─ product-requirements.md
│  ├─ architecture.md
│  ├─ data-dictionary.md
│  ├─ import-formats.md
│  ├─ calculation-rules.md
│  ├─ validation-and-review.md
│  ├─ privacy-and-security.md
│  ├─ decisions/
│  └─ handoffs/
├─ apps/desktop/
├─ crates/domain/
├─ crates/application/
├─ crates/adapters-import/
├─ crates/adapters-export/
├─ crates/persistence/
├─ fixtures/synthetic/
├─ migrations/
└─ tests/{unit,integration,golden}/
```

For a TypeScript-only stack, use `packages/` in place of `crates/`. Each user project should have a local database, import manifests, original files (if copied), rebuildable previews, exports by revision, and backups. Keep project data separate from application source.

## Minimum data and provenance model

Create stable IDs and explicit units for at least: Project, SourceFile, Drawing, Layer, Equipment, Port/Signal, Connection, CableSpec, Route, RouteSegment, RoutingRule, CableAssignment, TakeoffRevision, ReviewChange, ValidationFinding, and Export.

For each source, retain a checksum and import/parser version. References must let a reviewer return to evidence: file + sheet + row/cell for spreadsheets; page + bounding box for PDFs; drawing + layout + entity handle/layer/block/attribute for CAD. Preserve original CAD coordinates and record any coordinate transformation/calibration.

Every takeoff revision records input hash, calculation engine version, rule/catalog revisions, author/date, notes, and review state. Do not make raw source data disappear when normalized values are edited.

## Deterministic route calculation contract

```text
measured_path = sum(measured route segment lengths)
required_length = measured_path
                + explicit vertical transitions
                + approved slack
                + approved service loops
                + other explicitly approved allowances
```

Each term is a measured segment or a visible, named, approved rule. No hidden fudge factor, learned estimate, straight-line fallback, or invented connector allowance. If an input is missing, return an unresolved result with a validation finding, not a guessed number. Select a standard stock length only from an approved, versioned catalog using a visible selection policy.

## Review and acceptance behavior

The reviewer must be able to:

- See imported sources and parsed values alongside their evidence.
- Map layers, block attributes, spreadsheet columns, and PDF calibration points.
- Inspect equipment/connection positions and route segments on a drawing.
- Edit route geometry, explicit rule values, cable assignments, quantities, and notes.
- See which values are measured, imported, rule-derived, manually entered, or unresolved.
- See warnings/errors, resolve warnings with a reason, and understand what blocks approval.
- Recalculate stale results, compare against historical final lists, and inspect every change.
- Approve a frozen revision and export it to CSV, XLSX, and PDF.

Historical comparisons must show differences and possible reasons. They must not auto-tune rules or alter a cable length.

## Verification expectations

Use focused automated checks and manual acceptance. Include hand-calculated golden scenarios for units, route sums, explicit allowances, standard-length selection boundaries, missing evidence, provenance, import/re-import diff, stale invalidation, and export contents. Verify the packaged app opens a project and exports while network access is disabled. Use only synthetic or authorized sanitized fixtures. Report any checks not run and why.

## Parallel work and handoff requirement

If using sub-agents or an orchestrator, **every worker and every orchestrator must create its own Markdown handoff/status file** under `docs/handoffs/`. The parent/orchestrator must read each child file before integration and write its own integration handoff. Never overwrite another worker's handoff.

Required handoff fields:

```markdown
# Handoff: <worker or orchestrator>
- Date:
- Milestone/task:
- Status: complete | in progress | blocked
- Scope and acceptance criteria:
- Files changed:
- Decisions and rationale:
- Checks run and results:
- Known issues / risks:
- Remaining work:
- Next exact action:
- Integration notes for parent/orchestrator:
```

## First prompt for Claude Code

```text
We are starting CablePath AV, a local-first AV cable route takeoff application.
Read the supplied CablePath AV Claude Code Starter Brief and the companion
implementation plan in full before acting. Treat their product requirements as
the source of truth. Begin with the First milestone: discover before building.

Inspect the current repository and any available sample inputs. Do not assume
either exists, do not overwrite existing files, and do not commit real project
data. Report what is present, then create the inventory, format support matrix,
CAD ingestion ADR, desktop stack ADR or unresolved questions, and a minimal
offline ingestion prototype only if representative/synthetic files permit it.
Do not begin the full application implementation until the CAD/units/offline
risks and initial architecture have been recorded.

Keep every action local. Do not use hosted AI, cloud services, paid APIs, or
network-dependent runtime features. Never invent a cable length. Any unknown
length must remain unresolved. If you delegate work, every sub-agent and the
orchestrator must write a separate Markdown handoff/status file in
docs/handoffs/, and you must read those files before integration.

At the end of this milestone, report files created, evidence/checks, decisions,
unknowns requiring my input, and the exact next implementation step. Do not
claim support for any drawing format that was not demonstrated.
```

## How to judge progress

Progress is acceptable only when it produces reviewable artifacts or demonstrated behavior tied to acceptance criteria. A promising mockup is not evidence that a parser works; a calculated number without provenance is not a valid result; and a successful export is not an approved takeoff unless it came from a reviewed frozen revision.
