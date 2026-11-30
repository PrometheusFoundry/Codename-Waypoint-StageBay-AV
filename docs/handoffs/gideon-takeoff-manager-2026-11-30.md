# Handoff: live takeoff manager, first increment (revamp stage 10a, spec §10)

- Owner: GIDEON (cloud session)
- Date: 2026-11-30
- Status: VERIFIED in the cloud (tests, clippy, wasm32, real Tauri window on Linux, synthetic data). Windows NOT RUN.
- Objective: spec §10 "Live Takeoff Manager". The takeoff was already derived by the core from routes and the pull sheet (no separate copy). This stage adds sorting, multi-selection, bulk cable-type assignment, export of the selection, search and filter on the Takeoff page, and "click a row → the route on the plan".

## Verified accomplishments
- **Core** (`ProjectWorkspace`):
  - `set_cable_type_many(ids, family)`: one type (or `None` to clear) on every listed cable, in one save. All or nothing: refused for an empty selection, a cable without a traced route (pull sheet line, named in the message), an unknown id, or an unknown/archived type. `PlanSession::set_cable_type_many` checks every id and the type before changing anything.
  - `export_selection(format, generated_at, ids)`: CSV/XLSX/PDF of only those cables, in cable-list order, totals computed by the core for those cables only (`summarize`), written as `<project>-takeoff-selection-<stamp>.<ext>` (never overwrites). Empty or unknown ids refused, nothing written. `cable_list` was split into `cable_list_parts` so both exports share the same lines and results.
- **Tauri:** `ws_set_cable_type_many(routeIds, family)`, `ws_export_selection(format, routeIds)`.
- **UI:**
  - `TakeoffTable`: sortable headers (#, type, De, À, measured, total; click again to reverse, a third time back to list order; natural id order "C-2" < "C-10"; lines without a value always last; lengths compared as core µm). Row checkboxes and a header box that ticks the rows shown (filter + search). The dock under the plan keeps the boxes disabled.
  - Takeoff page: search (id, De, À, type, label) and filter, shared with the dock; `BulkBar` (count of ticked cables still in the list, "Désélectionner", type select with "Retirer le type", "Attribuer à la sélection", "Exporter la sélection" CSV/Excel/PDF, a note naming untraced cables in the selection, which disables assignment).
  - The selection lives in the workspace signals, so it survives the screen rebuild after an assignment.
  - Clicking a cable on the Takeoff page opens Plans with that route selected and framed (`canvas::route_view_box`, 15 % margin each side, never past the zoom limits).

## Decisions
- Bulk assignment is refused, not partial, when the selection holds untraced cables. The UI names them and disables the button, so the operator decides (trace them or untick them).
- Sorting is display only and resets to the core's list order on the third click; the core order (pull sheet order first) stays the default.
- "Bulk slack adjustment" is not a per-cable action: slack is a rule per cable family (ADR-0003), edited in Réglages. Not duplicated here.

## Files changed
- crates/app-core/src/{plan,workspace}.rs, crates/app-core/tests/takeoff_bulk.rs (new)
- apps/desktop-tauri/src-tauri/src/lib.rs
- apps/desktop-ui/src/{api,app,canvas,inventory,plan,project_ui,sections,shell,takeoff,workspace_state}.rs, style.css, tests/takeoff_manager.rs (new)

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: VERIFIED, 488 passed, 0 failed. New:
  - core (3): assignment saved and reopened, canonical family name, only selected cables changed, resolved after assignment, clear with `None`; every refusal leaves state and saved project identical; selection export in list order with an untraced line, totals for the selection, xlsx/pdf, refusals write nothing;
  - UI (9): natural id order, sorting with missing values last both ways, select-all of shown rows, table checkboxes and sort headers, bulk bar count/untraced note/options, Takeoff page with and without a project, type choices, route framing maths, command arguments.
- clippy `-D warnings` (workspace all targets; wasm32 `--features tauri`) and fmt: VERIFIED clean.
- Real Tauri window (release build), synthetic venue DXF, 3 traced cables, synthetic inventory, `pull9.csv` (3 untraced sheet lines):
  - sort by # asc/desc/back to list order;
  - ticked C-001 and C-002, chose XLR3, assigned: both resolved (131' 2 13/16"), C-003 untouched, selection kept;
  - ticked SPK-L-01 too: note names it, assignment disabled;
  - exported the selection to CSV: 3 cables, 1 unresolved, `Salle_710-takeoff-selection-….csv`;
  - filter "Non résolus" + header box: 4 shown, 4 ticked;
  - clicked C-003: Plans opened, route details shown, viewBox went from the whole drawing to 9100 × 9100 around the route. No alerts.
  - Screenshots: project files `cablepath/e2e-2026-11-30-takeoff-bulk/`.
- Windows: NOT RUN.

## Known issues
- No inline editing in the table yet (route details still edit one cable).
- No grouping, no bulk source/destination editing, no bulk route grouping, no bulk validation (§12 validation engine not built).
- The dock under the plan has no multi-selection (by design for now).
- Drawing labels show the type only in route details; there is no type label on the plan.

## Remaining §10 work (next increments)
- 10b: grouping (by type, De, À, status) with group totals from the core; inline edit of notes and type in the table.
- 10c: bulk De/À editing for sheet lines (as manual edits, 9f) and bulk validation once §12 exists.

## Next step
Stage 10b: grouping and inline editing in the takeoff.
