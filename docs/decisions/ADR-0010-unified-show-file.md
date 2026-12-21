# ADR-0010: Unified show file: one Master Show File, configurable department workspaces

- Status: **PROPOSED**. Phase 1 starts immediately after this PR on Mubeen's instruction (secondary implementation prompt, 2026-12-20); each phase is a small draft PR. Mubeen can redirect at any time.
- Date: 2026-12-20
- Inputs read: `CLAUDE.md`, `AGENTS.md`, ADR-0002, ADR-0007 (archive), ADR-0009 (show control, draft PR 137), `docs/roadmap/master-spec-2026-12-20.md` §2-3, `crates/project-store` (migrations 1-15, `archive.rs`, `backups.rs`), the crate list. Agents invoked: GIDEON (this session) only. No FORGE, ORACLE or CRITIC run yet (CRITIC review of this ADR is queued, see Next).

## 1. Current architecture (assessment)

| Layer | Today | Consequence for this work |
|---|---|---|
| Store | One `project.cablepath/` folder = one SQLite file, 15 migrations (PR 137 adds 16), forward-only, `STRICT`, integer µm, append-only history tables guarded by triggers, auto backup before migrate, zip archive with SHA-256 manifest | Reuse as is. The Master Show File **is** this database. No second store. |
| Domain | Pure crates (`domain`, `cad`, `ledwall`, `signalflow`, `timing`, `labels`, `inventory`, `pullsheet`) | New domain logic goes in a new pure crate `showfile`, no I/O and no clock reads. |
| Commands | `app-core` (workspace, library, validation, signal, timing) and `app-dto`; Tauri shell; Leptos UI with Engineering / Production / Live workspaces | A "workspace" in the UI is a layout. A department workspace is a different thing; the UI term stays "département". |
| Identity and ownership | None. No users, no departments, no per-record owner. `approver` on slack policies is free text. | Everything below is new. |
| Existing modules | Takeoff (routes, shared runs, library), pull sheet, validation dispositions, signal flow, run of show, show control (PR 137), LED wall (pure crate, not yet persisted), labels | They stay authoritative for their own data. The show file **references** them (§6). |
| Naming clash | "show" already means the run-of-show (`show_cues`, `timing`) and show control (`showctl`) | New code says **show file** (`showfile`, tables `sf_*`). The run of show becomes one record kind owned by a department. |

## 2. Unified show data model (proposal)

Generic, so departments and kinds are data, not code.

- `sf_show` (singleton): name, project number, client, venue, rooms, dates, contacts, status, schema marker. Present means "this project has a Master Show File".
- `sf_department`: stable id, key, name FR/EN, lead, status, `builtin_template` (nullable), archived. Created by the user or from templates (Audio, Video, Lighting, Staging/Rigging, Power, Communications, Scenic, IT/Network, Broadcast). **Templates are seed rows, editable and archivable; no department name appears in logic.**
- `sf_record`: stable id, `kind` (text, e.g. `equipment`, `task`, `led_wall`, `milestone`, `note`), `owner_dept` (nullable = Master / Technical Director), optional `source_ref` (`module:id`, §6), `revision`, `payload` (JSON, schema per kind, validated by the `showfile` crate), `created_at`, `updated_at`, `deleted_at` (tombstone).
- `sf_record_revision` (append-only, triggers refuse UPDATE and DELETE): record id, revision, payload, change note, actor, timestamp, `base_revision`, `deleted` flag. History never disappears; "delete" appends a tombstone revision.
- Later phases add `sf_ref` (record to record), `sf_dependency_rule`, `sf_layer`, `sf_change`, `sf_notification`, `sf_conflict`, `sf_grant`. Each is its own migration in its own PR.

Units rule: any length in a payload is integer µm produced by the engine; the show file never computes or fills a length.

## 3. Ownership model

1. Every record has exactly one owning department (or Master). Only the owner writes it directly.
2. A non-owner who needs a change files a **change request** (a proposed revision stored beside the record, §8); the owner accepts, edits or rejects. A record can carry an explicit `shared_edit` grant to named departments.
3. Shared information (a LED wall that Video owns but Lighting and Staging read) is **one record**, referenced, never copied.
4. Ownership transfer is itself a revision with a note.

## 4. Master Show File architecture

The Master is the same database viewed without a department filter: dashboard queries aggregate `sf_record` by department, kind, status and open change items. It stores no copy of any department data; it reads the authoritative rows and `source_ref` targets. Readiness figures are computed, never typed.

## 5. Departmental show files and synchronisation

- **Same machine (default):** a department file is a scoped workspace over the same database. No sync needed.
- **Different machines (offline-capable):** a department exports a **department package** (`.stagebay-dept`, a zip with manifest and SHA-256 per ADR-0007, containing the department's records, the read-only records it may see, and a base revision vector). The department edits offline and returns a **change package** (records with `base_revision`). The Master imports it through the existing staged import: preview diff, all-or-nothing apply, never silent.
- **Conflict rule:** compare `base_revision` with the current revision, not timestamps (clocks drift). Equal means fast-forward. Different means a row in `sf_conflict`, both versions kept, resolved by the owner or the Technical Director. Nothing is overwritten. Failed imports roll back and stay listed.
- No server, no merge service, no network call. A shared network folder or USB stick works because the exchange unit is a file.

## 6. Integration plan for existing modules

| Module | Step |
|---|---|
| Takeoff, routes, pull sheet, validation | Stay authoritative. A record with `source_ref = takeoff.route:<id>` indexes them for dashboards and ownership; revision comes from the module's own history. Phase 1 changes none of their tables or numbers. |
| Signal flow, run of show, show control | Same `source_ref` indexing; owner defaults to Audio/Video/Lighting by the user's choice, not by guess. |
| LED wall | Persisted as a `led_wall` record (owner Video) when its store lands (LED wall thread); the Phase 6 impact demo uses it. |
| Equipment / inventory | Equipment records become department-owned; the cable inventory stays the engine's catalog. |
| Drawings | Phase 5: a registered drawing becomes the master floor plan; layers are owned by departments (§8). |
| Export | Phase 7 reuses the `export` crate (CSV, XLSX, PDF). |

Indexing is read-only and never rewrites a module's data. If a referenced record disappears, the reference shows as unresolved; it is never repaired silently.

## 7. Permissions

Roles from the prompt (Technical Director, Department Head, Department Member, Production Manager, Viewer) are **bundles of grants**: `(principal, scope, access)` with scope = show, department, module or record, and access = none, read, write, admin. Grants are rows, so a user can create custom roles.

**Limit, stated plainly:** with local files and no server, permissions are enforced by the application and the import path, not cryptographically. Someone who edits the SQLite file by hand bypasses them. Tamper detection (signed change packages) is a later option and is **not claimed** here. The identity is a local profile (name, role), not authentication.

**As built (phase 8, migration 25).** Actions are read, write, acknowledge and manage. Roles are fixed bundles: Technical Director all four; Production Manager and Department Head read, write, acknowledge; Department Member read, write; Viewer read. A grant gives a person a role over a scope (show, department, module = a record kind inside a department, or one record), as allow or deny. The most specific level that has any grant for that person decides; a deny beats an allow at the same level. No grant means refused, except that a show with no grants at all is open (one operator, nothing configured). The first grant must make someone Technical Director of the whole show, and the last such grant cannot be revoked while others remain, so nobody is locked out. Grants are never deleted: revoking records who and when. Enforcement is in the app layer (`ProjectWorkspace`), not in the store, because package import is a separate, reviewed path. Custom roles as editable bundles are **not** built; the five roles are fixed.

## 8. Change management and drawings (later phases, fixed here so the model fits)

- Every revision can raise a **change**. `sf_dependency_rule` rows say "a change to kind K (or field F) of department A may affect department B"; rules are user-creatable. The prompt's pairs (audio-video, video-lighting, audio-staging, staging-power, power-all) ship as editable seed rules. Impact = rule lookup plus `sf_ref` edges; result = one notification per affected department, acknowledgeable, listed as unresolved until acknowledged. Rules flag possible impact; the system never claims a department "has accounted for" a change.
- Drawing layers are department-owned records anchored in drawing coordinates. A new drawing revision marks every layer "needs recheck"; layer content is never overwritten.

## 9. Migration of existing projects

A new migration only **adds** empty `sf_*` tables; existing data and exports are untouched, and the existing backup-before-migrate applies. Nothing is created on open. A "Create Master Show File" action seeds `sf_show` and, if wanted, the department templates. Projects that never use it behave exactly as today. Older app versions refuse the newer schema through the existing `SchemaTooNew` check.

## Options considered

| Option | For | Against |
|---|---|---|
| **A. One database, departments as rows, packages for offline exchange (chosen)** | Reuses store, backups, archive; one source of truth; matches "reference, not copy"; testable | Per-record permissions are application-level only |
| B. One SQLite file per department plus a master that copies | Simple isolation | Duplicated data, the exact silo problem to remove; copy drift |
| C. Server or CRDT sync service | Real-time multi-user | Violates the offline, no-service rule; large new surface |

## Phases (each: draft PR, tests, handoff; next only after the previous is verified)

1. Core: `showfile` crate (ids, kinds, revision rules, ownership checks), migration for `sf_show`, `sf_department`, `sf_record`, `sf_record_revision`, store API, tests, Master summary query.
2. Departments: create, edit, archive, templates, per-department list, user-created departments.
3. Sync: department package export, change package import with staged diff and conflicts.
4. Dependencies: references, rules, shared resources, unresolved tracking.
5. Shared drawings: master plan, department layers, overlays, drawing revisions.
6. Change management: impact, notifications, acknowledge, change log.
7. Reporting: department and master reports, CSV/XLSX/PDF.

UI text for each phase: French first with English entries (project i18n rule). Signals are never created inside an Effect.

## NOT claimed

Nothing in this ADR is implemented. Multi-machine exchange, macOS and any real multi-user event are NOT RUN until a phase proves them. Migration numbers: PR 137 holds 16; Phase 1 takes the next free number when it merges (rebase risk noted).

## Open questions for Mubeen

1. Is an application-level permission model acceptable for now, or is tamper-resistance (signed packages) needed before multi-machine use?
2. Should ownerless records (today's takeoff data) default to Master or to a "Cabling" department?
3. Is exchanging department packages by file acceptable as "synchronisation", or is a shared network folder watcher wanted later?
