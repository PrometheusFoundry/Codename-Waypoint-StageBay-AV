# Handoff: pull sheet columns and reconciliation (revamp stage 9a, spec §9)

- Owner: GIDEON (cloud session)
- Date: 2026-11-25
- Status: VERIFIED in the cloud (tests, clippy, wasm32, real Tauri window on Linux). Windows NOT RUN.
- Objective: first part of spec §9. Keep every sheet field the spec lists, compare the sheet with the routes, and show which traced cables a sheet update affects.

## Verified accomplishments
- **More sheet fields, kept as written** (`cablepath_pullsheet`):
  - `ColumnMapping` and `SheetRow` gain description, quantity, event, room and system.
  - Headers are found by French or English name (Désignation, Qté, Événement, Salle, Système...). "Item #" is accepted as the cable id.
  - Quantity is stored as raw text (`quantity_raw`): nothing is parsed or filled in at import.
  - The sheet diff compares the new fields too. Mapping rules version `PS-MAP-2026-11-25`.
- **Storage:** migration 9 adds the five columns to `planned_cables` (TEXT, default ''). A version 8 project opens with empty new columns (tested). The usual backup before migration applies.
- **Reconciliation** (`app_core::reconcile`, rules version `PS-RECON-2026-11-25`). Pure and read-only: it never changes a route, a link or a type. Findings, in sheet order then routes:
  - `SHEET_ITEM_NO_ROUTE`: sheet line with no route.
  - `ROUTE_NO_SHEET_REF`: route with no sheet line (only once a sheet is applied).
  - `CABLE_TYPE_MISMATCH`: sheet type differs from the route's type (case ignored), names both values.
  - `QUANTITY_MISMATCH`: sheet quantity differs from the number of linked routes. `QUANTITY_UNREADABLE` when the cell is not a whole number.
  - `MISSING_ENDPOINT`: origin and/or destination empty on the sheet, with the sheet row.
  - `DUPLICATE_RECORD`: same origin, destination, type and description as an earlier line (spaces and case ignored); names the first line.
  - `UNRESOLVED_ASSIGNMENT`: traced route with no type, or a type with no stock lengths.
  - Links go through a `Links` type. Today a route traced from a sheet line carries that line's id (one route per item), so many-to-many links can be added later without changing the checks.
- **Sheet update preview:** `traced_changed` lists the changed or removed lines that already have a route. Applying keeps the route and its cable type (tested).
- **Workspace state:** `sheet_lines` (the sheet's values as written) and `reconciliation` are in `WorkspaceStateDto`, saved with the project.
- **UI:**
  - Takeoff page: "Rapprochement feuille de tirage" panel, findings grouped by kind with counts, each finding has a button that selects its cable. "Feuille et parcours concordent" when there is nothing.
  - Route details: a folded "Feuille de tirage · ligne N (valeurs d'origine)" block with the non-empty sheet values.
  - Sheet review: the mapping table shows the new columns; a "Déjà tracés" list names traced lines the update changes.

## Decisions
- Reconciliation reports only. It never fixes, deletes or reassigns anything (spec: never overwrite route assignments on a sheet update).
- Quantity is compared with the number of linked routes, not multiplied into lengths: what quantity means for the takeoff is still an open question (same as library default quantity).
- A sheet type that is not in the library or inventory is not assigned to the route; the route shows "aucun type de câble choisi" plus the existing opening warning naming the sheet type. Nothing is guessed.
- `LineChange` keeps unboxed rows (`#[allow(clippy::large_enum_variant)]`): a diff is a short list built once per preview.

## Files changed
- crates/pullsheet/src/lib.rs, crates/pullsheet/tests/pullsheet.rs
- crates/project-store/src/{lib,workspace}.rs, crates/project-store/tests/workspace.rs
- crates/app-dto/src/lib.rs
- crates/app-core/src/{lib,workspace,reconcile (new)}.rs, crates/app-core/tests/reconciliation.rs (new)
- apps/desktop-ui/src/{app,details,project_ui,sections,shell}.rs, style.css, tests/{render,workspace_ui}.rs

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: VERIFIED, 444 passed, 0 failed. New tests: optional columns kept verbatim; a version 8 project migrates; every kind of finding reported once with exact messages; workspace end to end (apply, trace a line, findings, update preview names the traced line, route and type kept, reopen gives the same lines and findings); UI render of the panel and the details block.
- clippy `-D warnings` (workspace and wasm32 `--features tauri`) and fmt: VERIFIED clean.
- Real Tauri window, synthetic venue drawing and a synthetic 3-line sheet (Item #/Désignation/Qté/Départ/Arrivée/Type/Événement/Salle/Système/Notes):
  - All ten columns were mapped automatically.
  - Before tracing: 3 lines without route, MON-09 destination missing (row 4).
  - After tracing PJ-01 from its line and drawing C-001 (RACK-01 → SPK-R): 7 findings (2 without route, C-001 without sheet line, 2 unresolved types, PJ-01 quantity 2 vs 1, MON-09 endpoint).
  - Route details for PJ-01 showed "ligne 3" with Projecteur, 2, RACK-01, PJ-01, SDI, Gala, 517A, Vidéo.
  - Updating the sheet (PJ-01 quantity 1) listed PJ-01 under "Déjà tracés"; after applying, the quantity finding was gone and the route was kept. No alerts.
  - Screenshots: project files `cablepath/e2e-2026-11-25-pullsheet-recon/`.
- Windows: NOT RUN.

## Known issues / remaining §9 work
- XLSX import: needs a reader crate (for example calamine). Its license, offline behaviour and maintenance cost must be documented before it is added.
- Explicit links: one item to several routes and several items to one route, with link/unlink in the UI.
- Manual edits kept beside the sheet's original values.
- Manual column mapping in the UI (the explicit mapping exists in the core only).
- PDF extraction: likely not practical offline without a heavy dependency; needs a decision.
- Still open from 7b: "default source/destination rules" and how default quantity should be used.

## Next step
Stage 9b: explicit item↔route links (many-to-many) stored in the project, with link/unlink in route details, reconciliation reading them through `Links`.
