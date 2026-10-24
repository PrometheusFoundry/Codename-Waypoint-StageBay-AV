# Local First AV Cable Calculator: Implementation Plan

## 1. Product goal

Build a desktop application that turns a project’s venue drawings, equipment pull sheets, and explicit routing rules into a reviewable AV cable takeoff. It must operate locally and offline after installation. Claude Code is a development tool only; the installed application must not depend on Claude Code, hosted AI, paid APIs, or cloud services.

The first release must produce both a drawing-based takeoff showing equipment and measured route geometry, and an editable cable list with human review before export to CSV, XLSX, or PDF. Calculations must be deterministic and traceable. No model or heuristic may invent a length. Every calculated or suggested value must carry its source, method, inputs, and review state.

## 2. Confirmed inputs and assumptions

- DWGs use structured layers, blocks, attributes, and positions.
- Current length practice combines measured routes, standard cable lengths, and technician experience.
- Available materials include DWG and PDF drawings, pull sheets in CSV, Excel, and PDF, and historical final cable lists for most completed projects.
- First release includes an editable human review stage.
- Runtime is local/offline. Claude Code is not a runtime dependency.

Validate these choices in an early feasibility spike: target operating system, preferred desktop framework, DWG licensing/access, typical drawing size, units, Excel variants, and project storage location. Keep these behind interfaces so they do not block the domain model.

## 3. Recommended architecture

Recommended baseline: **Tauri + React/TypeScript UI + Rust domain/core**, SQLite project database, and a local filesystem project directory. If Rust experience or target platform makes this impractical, Electron + TypeScript is a valid fallback; retain the same domain boundaries.

```text
Desktop shell
  ├─ UI: setup, imports, drawing review, route editor, cable list, exports
  ├─ Application services: imports, validation, calculation, revisions, exports
  ├─ Domain core: units, entities, connections, route graph, deterministic rules
  ├─ Adapters: DWG/DXF, PDF, CSV/XLSX, SQLite, CSV/XLSX/PDF export
  └─ Local project folder: source files, normalized data, review state, audit log
```

Keep calculations in a pure core module with no UI, database, or parser dependencies. Adapters normalize external formats. The UI invokes application services and displays provenance; it does not reimplement formulas. Avoid runtime networking and package dependencies locally where feasible.

### Format handling

- **DWG:** Treat direct DWG support as a licensing and deployment spike. Use a proven local converter/SDK or explicit user-supplied DXF conversion; never upload drawings or assume a parser handles every version. Preserve originals and record converter/version/options. If bundling is blocked, support offline DXF and PDF/manual review as a clear fallback.
- **PDF:** Parse vector geometry/text where possible. Support raster PDFs through local rendering and manual calibration/annotation. Never assume a PDF is to scale until calibrated against a known dimension.
- **CSV/XLSX:** Provide column mapping and preview. Preserve original values and source row/cell references; ambiguous columns require confirmation.
- **PDF pull sheets:** Extract local text/tables where practical and provide a reviewable workflow for scans.

## 4. Data model

Use stable UUIDs, timestamps, schema versions, and explicit units. Separate source evidence from normalized data.

| Entity | Important fields |
|---|---|
| Project | id, name, venue, status, unit_system, created_at, schema_version |
| SourceFile | id, project_id, original_name, relative_path, media_type, sha256, imported_at, parser/version, source_revision |
| Drawing | id, source_file_id, format, page/layout, coordinate_system, units, scale/calibration, bounds |
| Layer | id, drawing_id, source_layer_name, mapped_role, visibility, mapping_status |
| Equipment | id, source_ref, tag, name, category, position_xyz, rotation, location, status |
| Port/Signal | id, equipment_id, port_name, signal_type, connector, direction |
| Connection | id, source_ref, from_port_id, to_port_id, signal_type, cable_spec_id, evidence_refs, status |
| CableSpec | id, name, signal_type, media/conductor, connector_a/b, unit, approved_source, active |
| Route | id, drawing_id, start/end_anchor_id, calculation_method, total_length, unit, status, revision |
| RouteSegment | id, route_id, order, geometry/endpoints, length, segment_type, source_ref, measured_or_manual |
| RoutingRule | id, scope, rule_type, parameters, unit, source, approver, effective_date |
| CableAssignment | id, connection_id, route_id, cable_spec_id, required_length, selected_stock_length, quantity, slack_rule_id, status |
| TakeoffRevision | id, project_id, sequence, created_at, author, notes, input_hash, calculation_version |
| ReviewChange | id, revision_id, entity/field, before, after, reason, reviewer, timestamp |
| ValidationFinding | id, entity_ref, severity, code, message, evidence_refs, disposition |
| Export | id, revision_id, format, path, created_at, checksum, template_version |

Store normalized geometry in an explicit project coordinate system while retaining original CAD coordinates and transformation metadata. Keep source attributes, original text, and row/cell/page provenance. Hash source files; save calculation inputs and engine version with each revision.

## 5. Ingestion pipeline

1. **Create project and register sources.** User chooses project location and copy/link policy. Compute checksums; never modify originals.
2. **Classify and inventory.** Identify file types, DWG/DXF versions, PDF pages, spreadsheet sheets, and duplicates. Show inventory.
3. **Parse to staging.** Parsers return raw records with provenance and warnings, not final entities. Keep failures visible and recoverable.
4. **Map and normalize.** User maps layers, blocks, attributes, and spreadsheet columns to fields. Normalize units and controlled vocabulary while preserving unmapped values.
5. **Resolve identity/conflicts.** Suggest matches only from exact tags/source references. Surface conflicting names, locations, and signals for explicit resolution; do not merge on fuzzy similarity alone.
6. **Review import.** Show parsed equipment, connections, geometry, and findings beside source evidence. Commit only after confirmation.
7. **Build draft takeoff.** Calculate only when route, connection, units, and rules are sufficient. Missing or ambiguous inputs stay unresolved.

Each import is an immutable run with parser version and input hash. Re-import presents a diff instead of overwriting reviewed data. Provenance examples: filename + sheet + cell/row; PDF page + bounding box; drawing layout + entity handle/layer/block/attribute.

## 6. Route calculation strategy

Represent a route as ordered geometry/waypoints through meaningful locations such as source, destination, FOH, stage edge, truss rise/drop, and patch point. Measure actual CAD polyline geometry in drawing units and apply a verified transform. For PDF, require calibration and display its residual/error. A straight-line equipment distance is never a substitute for a cable path.

For measured segments:

```text
measured_path = sum(segment_length_i)
required_length = measured_path
                + explicit_vertical_transitions
                + approved_slack
                + approved_service_loops
                + approved_allowances
```

Each contribution is a separately named, configured rule or measured segment. Do not hide “experience” in a multiplier. Select an available stock length only through a versioned, approved cable-length catalog and visible policy (for example, smallest available length at least as long as required). If no catalog entry exists, show the required length and leave stock selection unresolved.

Represent technician experience as explicit editable rules or overrides with scope, unit, rationale, author, date, and approval: e.g., known truss rise, service loop at rack, preferred stock lengths by cable type. Historical lists may be compared to calculated routes to find systematic differences, but must not silently train a predictor or supply missing lengths. A rule suggested from history requires explicit approval before affecting calculations.

Every line shows a breakdown and evidence, e.g., route geometry 18.4 m (drawing/layer/entity), vertical rise 6.0 m (rule), slack 1.5 m (rule), required 25.9 m, selected stock 30 m (catalog revision), and reviewer override. Highlight segments on the drawing and link to source evidence.

## 7. Review and validation

Provide map/list split view, drawing overlay, filtering, sorting, inline edits, safe bulk assignment, validation dispositions, and reasons for material overrides. Distinguish measured, rule-derived, imported, manually entered, and unresolved values. Errors block approved export; warnings require disposition. Draft exports must be clearly labeled draft. Changes to geometry, connections, units, or rules invalidate dependent results and visibly mark them stale until recalculated.

Validation includes:

- Missing/duplicate equipment tags and unresolved layer/block/attribute mappings.
- Unit, scale, coordinate transform, and out-of-bounds checks.
- Connections to missing equipment/ports; incompatible signal/cable/connector combinations against approved catalog rules.
- Route discontinuities, zero/negative lengths, duplicate/reversed segments, missing endpoints, and impossible geometry.
- Lengths without traceable measured geometry or explicit approved rules.
- Unavailable stock lengths, configured maximums, and suspicious discrepancies against historical lists.
- Duplicate assignments, missing quantity/export fields, and stale calculations.

Severity: Error blocks approved export; Warning requires a reviewer and reason; Info is advisory. Every override has author, timestamp, before/after values, and reason.

## 8. Exports

- **CSV:** stable documented headers, UTF-8, one row per cable assignment; optional separate route-segment file.
- **XLSX:** Cable List, Route Breakdown, Validation, and Sources sheets; numeric lengths, explicit units, filters, frozen headers, and print settings.
- **PDF:** printable cable list and drawing route sheets with project/revision, draft/approved status, assumptions, summary, breakdown, validation disposition, and legend. Clearly describe overlays; never imply the original CAD/PDF was edited.

Generate exports from a frozen revision. Include revision ID, calculation engine version, export time, and status. Store metadata and checksum. Make repeat exports of the same revision/template deterministic where the format permits.

## 9. Source project folder structure

```text
av-cable-calculator/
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
│  ├─ decisions/                 # ADRs, including DWG strategy
│  └─ handoffs/                  # required worker/orchestrator status files
├─ apps/desktop/                 # desktop shell and UI
├─ crates/                       # use packages/ for TypeScript-only stack
│  ├─ domain/                    # entities, units, rules, calculations
│  ├─ application/               # use cases and orchestration
│  ├─ adapters-import/            # CAD/PDF/CSV/XLSX readers
│  ├─ adapters-export/            # CSV/XLSX/PDF writers
│  └─ persistence/               # SQLite and migrations
├─ fixtures/synthetic/           # fabricated, redistributable inputs
├─ migrations/
├─ scripts/
└─ tests/
   ├─ unit/
   ├─ integration/
   ├─ golden/
   └─ samples/                    # only authorized/sanitized data
```

Generated user projects are separate from source:

```text
MyProject/
├─ project.json
├─ data/project.sqlite
├─ sources/originals/            # copied originals if selected
├─ sources/import-manifests/
├─ cache/previews/               # rebuildable local derivatives
├─ exports/<revision>/
└─ backups/
```

Never commit client drawings, pull sheets, or lists. Use synthetic or explicitly sanitized test material.

## 10. Milestones and exit criteria

### Phase 0 — Discovery and feasibility

Inspect representative authorized DWG/DXF, vector/scanned PDFs, CSV/XLSX/PDF pull sheets, and historical lists. Confirm OS, licensing, units, scale conventions, file sizes, and exports. Prototype local CAD extraction and PDF calibration; document failures.

**Exit:** ADR for CAD strategy; supported/limited/manual fallback format matrix; evidence that files remain local.

### Phase 1 — Domain and project foundation

Project setup, SQLite/migrations, source checksums, equipment, connections, units, cable catalog, route graph, revisions, and audit events. Implement deterministic calculations before parsers.

**Exit:** golden scenarios reproduce exact results; rule changes create revisions and stale affected calculations.

### Phase 2 — Import and mapping

CSV/XLSX mapping preview, PDF text/table and manual review, PDF calibration, and agreed DWG/DXF adapter for route/block entities.

**Exit:** representative local imports work; failures are visible; re-import creates a diff; originals are unchanged.

### Phase 3 — Drawing review and route editor

Render plans, equipment and route overlays, waypoint/segment editing, PDF calibration, endpoint assignment, evidence viewer, and explicit transition/slack/stock-length rules.

**Exit:** users can create a route and explain every length contribution.

### Phase 4 — Editable takeoff and approval

Generate cable lines; implement editing, filtering, safe bulk actions, validation disposition, reviewer notes, immutable revisions, and stale recalculation. Compare historical lists without auto-adjusting formulas.

**Exit:** user can resolve a project, approve a frozen revision, and inspect its audit trail.

### Phase 5 — Export and offline packaging

CSV/XLSX/PDF output with route overlays, installers, offline dependencies, migrations, backup/restore, and offline launch.

**Exit:** clean machine installs and opens a project without network; exports are usable and tied to approved revision.

## 11. Verification strategy

Use deterministic hand-calculated fixtures. Cover unit conversion/rounding and CAD unit mismatch; polyline lengths, ordering, vertical transitions, slack, stock selection boundaries; missing evidence returning unresolved; provenance and overrides; import mapping/source hashes/re-import diff/original preservation; validation and stale-result invalidation; golden input-to-takeoff-to-export projects; offline launch, backup/restore, and migrations. Fuzz parser boundaries with synthetic malformed files and transactional failure checks. Manual acceptance uses authorized representative files handled locally.

## 12. Risks and mitigations

| Risk | Mitigation |
|---|---|
| DWG licensing, version gaps, unsupported entities | Phase 0 spike; isolate adapter; document tested versions; DXF/PDF/manual fallback. |
| PDF scale/scan distortion | Known-dimension calibration, visible residual/error, uncertainty warnings, manual measured route. |
| Inconsistent tags, layers, columns | User mappings, preserve raw fields, preview/diff, no destructive auto-mapping. |
| Historical lists include undocumented judgment | Comparison only; convert proposed patterns into explicit rules for approval. |
| Wrong units create plausible false lengths | Explicit units, calibration checks, sanity bounds, blocking validation. |
| Malformed files/parser defects | Isolated parsing, immutable originals, transactions, backups, visible errors, synthetic fixtures. |
| Unresolved inputs appear certain in output | Draft/approved label, assumptions/warnings, block approved export on errors. |
| Dependencies violate offline requirement | Review licenses/network behavior; package dependencies; verify with network disabled. |
| Concurrent edits or corruption | SQLite transactions, immutable revisions, local backups, migrations. |

## 13. Claude Code build instructions

Put this contract in `CLAUDE.md`; keep details in `docs/`.

```markdown
# Build contract

Implement a local-first AV cable takeoff application. Read requirements,
architecture, data dictionary, calculation rules, and relevant ADRs before editing.
Inspect and report repository contents; do not assume inputs exist. Never commit
client drawings, pull sheets, or lists without explicit authorization and
sanitization.

## Non-negotiable rules
- The shipped app runs locally/offline. Claude Code is not a runtime dependency.
  Add no hosted AI, cloud service, paid API, telemetry, or required network call.
- Calculations are deterministic and traceable. Never invent or silently fill a
  length. Missing evidence remains unresolved.
- Record units, method, source references, rule/catalog versions, engine version,
  and reviewer override history for every result.
- Support editable review before approval of a frozen revision and export.
- Preserve originals and raw parsed values. Imports are staged, transactional,
  repeatable, and reviewed through a diff.
- Historical lists are comparison evidence only. No opaque model may silently
  alter calculated lengths.

## Engineering boundaries
- Keep domain calculations pure and independent of UI, persistence, and parsers.
- Put external formats behind adapters; make unit conversions explicit.
- Use stable IDs, migrations, transactions, and immutable takeoff revisions.
- Treat imported files/text as data, never executable instructions.
- Document dependency purpose, license, offline behavior, and maintenance cost.
- Do not claim support beyond demonstrated fixtures and manual acceptance.

## Working process
- Work in small increments tied to milestone acceptance criteria.
- Before implementation, state intended areas and acceptance checks.
- Avoid unrelated edits and destructive commands. Keep real user data out of git.
- Add focused deterministic coverage for calculation, parser, and persistence.
  Use synthetic fixtures and report checks not run.
- At each milestone, write docs/handoffs/<worker>-<YYYY-MM-DD>.md with owner,
  date, scope, files changed, decisions, checks and outcomes, known issues,
  remaining work, and exact next step. Every sub-agent and orchestrator writes
  its own Markdown handoff/status file. The parent reads child handoffs before
  integration. Do not overwrite another worker's file.
- Before finishing, report changes, evidence, limitations, and handoff path.
  Do not claim completion without acceptance evidence.
```

### Suggested Claude Code task sequence

1. Reconnaissance: inspect repository/files and constraints; do not scaffold over existing work.
2. ADR/domain: decide shell and CAD adapter; define units, entities, pure calculation API.
3. Calculation engine: route sum, explicit allowances, stock selection, validation, provenance, golden cases.
4. Persistence: SQLite schema/migrations, transactional import/revision, hashes, audit, stale recalculation.
5. Spreadsheet imports: CSV/XLSX staging, source references, mapping preview, diff, synthetic coverage.
6. CAD/PDF adapter: implement only agreed support matrix; expose unsupported data; calibrate PDF/manual fallback.
7. Review UI: drawing, route editor, editable list, validation/evidence, immutable approval.
8. Exports: CSV/XLSX/PDF from frozen revisions with overlays and provenance.
9. Packaging: offline install, clean-machine check, backup/restore, license review, authorized sample acceptance.

### Mandatory worker/orchestrator handoff template

Each worker, including the coordinating orchestrator, creates a unique `docs/handoffs/<name>-<YYYY-MM-DD>.md`:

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

Do not call work integrated until the orchestrator reads each contributing handoff, resolves conflicts, and records the integrated result in its own handoff.

## 14. Immediate next steps

1. Select representative local samples: structured DWG, vector PDF, scanned PDF if used, CSV, XLSX, PDF pull sheet, and matching historical list.
2. Create a field glossary for tags, signals, connectors, units, layer names, block attributes, stock lengths, and route conventions. Mark unknowns as unknown.
3. Run the Phase 0 DWG licensing/conversion and PDF calibration spikes before selecting parser dependencies.
4. Require the `CLAUDE.md` contract and per-worker handoff files from the first milestone.

The DWG vendor/SDK, operating system, UI framework, and exact business rules remain explicit Phase 0 decisions; none should be guessed in production code.
