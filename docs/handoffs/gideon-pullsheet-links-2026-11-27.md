# Handoff: explicit pull sheet links (revamp stage 9b, spec §9)

- Owner: GIDEON (cloud session)
- Date: 2026-11-27 (work done 2026-11-25)
- Status: VERIFIED in the cloud (tests, clippy, wasm32, real Tauri window on Linux). Windows NOT RUN.
- Objective: spec §9 "one item may reference several routes and several items one route", and "never delete or overwrite route assignments during a sheet update".

## Verified accomplishments
- **Storage:** migration 10 adds `sheet_links (position, cable_id, route_id, UNIQUE(cable_id, route_id))`. It backfills each route whose id equals a sheet line's id, which is exactly the implicit link used before, so an existing project shows the same thing after the upgrade (tested on a version 9 file). `WorkspaceRecord.links: Vec<SheetLinkRecord>` is saved and loaded with the rest of the workspace.
- **Core** (`ProjectWorkspace`):
  - `link_route(cable_id, route_id)`: refused for an unknown line, an unknown route, or an existing link.
  - `unlink_route(cable_id, route_id)`: refused when the link does not exist. A route traced from a line carries its id and keeps that link; the message says to remove the route instead. This keeps one row per id in the cable list.
  - `trace_planned` adds the line's own link.
  - `remove_route` and `undo_last` drop only the removed route's links. The lines stay.
  - A sheet update never removes a link. A line with the id of an existing route gets that link added (same as before links were explicit).
- **Cable list:** each line lists its linked routes, each route once, under the first line that links it. A line with at least one linked route no longer shows a "non tracé" row.
- **Reconciliation** (rules version `PS-RECON-2026-11-25b`): reads the stored links. Quantity is compared with the number of linked routes. A route whose only links point to lines missing from the sheet is reported as `ROUTE_NO_SHEET_REF` and names them ("lié à PJ-01, absent de la feuille"). The link is kept, so it works again if the line comes back.
- **Sheet preview:** `traced_changed` uses the links; `traced_not_in_sheet` lists routes with no link to a line of the new sheet.
- **DTO / desktop:** `WorkspaceStateDto.sheet_links` (`SheetLinkDto`); Tauri `ws_link_route`, `ws_unlink_route`.
- **UI:** route details show "Lignes de la feuille": a chip per linked line (× to unlink, no × on the route's own line), a select of the other lines, and "Lier". The original sheet values are shown for each linked line.

## Decisions
- The line ↔ route link is stored apart from both lines and routes, so a sheet update (which replaces lines) cannot touch it.
- Links to lines that left the sheet are kept and reported, never dropped silently.
- Tracing another route for a line with quantity 2 is done by drawing it and linking it. A one-click "trace another route for this line" can come later if it's wanted.

## Files changed
- crates/project-store/src/{lib,workspace}.rs, crates/project-store/tests/workspace.rs
- crates/app-dto/src/lib.rs
- crates/app-core/src/{reconcile,workspace}.rs, crates/app-core/tests/reconciliation.rs
- apps/desktop-tauri/src-tauri/src/lib.rs
- apps/desktop-ui/src/{api,app,details,project_ui}.rs, style.css, tests/{render,workspace_ui}.rs

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: VERIFIED, 449 passed, 0 failed. New tests cover: v9 → v10 backfill; links saved with the workspace; links both ways and stale links in reconciliation; link, unlink and every refusal; sheet update keeping links and the line coming back; remove and undo dropping only their links; reopen; UI render of chips, unlink and options; command arguments.
- clippy `-D warnings` (workspace and wasm32 `--features tauri`) and fmt: VERIFIED clean.
- Real Tauri window, synthetic venue drawing and 3-line sheet:
  - PJ-01 traced from its line; C-001 drawn freely (RACK-01 → PJ-01), shown as "Aucune" line.
  - Linking C-001 to PJ-01 removed the option from the list and cleared the quantity finding.
  - Linking it also to SPK-L-01 removed the "non tracé" SPK-L-01 row; unlinking brought it back.
  - The PJ-01 route has no × on its own line.
  - A sheet without PJ-01: the preview listed PJ-01 under "Déjà tracés"; after applying, both routes were reported "lié à PJ-01, absent de la feuille". No alerts.
  - Screenshots: project files `cablepath/e2e-2026-11-27-pullsheet-links/`.
- Windows: NOT RUN.

## Remaining §9 work
- XLSX import (needs a reader crate; document license, offline behaviour and maintenance cost first).
- Manual edits kept beside the sheet's original values.
- Manual column mapping in the UI.
- PDF extraction decision.
- Open questions: "default source/destination rules"; whether quantity multiplies lengths.

## Next step
Stage 9c: XLSX pull sheet import, starting with the dependency note (calamine or similar) for approval.
