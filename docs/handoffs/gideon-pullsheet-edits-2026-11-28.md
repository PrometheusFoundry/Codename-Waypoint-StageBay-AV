# Handoff: manual edits beside the pull sheet's original values (revamp stage 9f, spec §9)

- Owner: GIDEON (cloud session)
- Date: 2026-11-28
- Status: VERIFIED in the cloud (tests, clippy, wasm32, real Tauri window on Linux). Windows NOT RUN.
- Objective: spec §9 "Clearly distinguish between original pull-sheet values and manually edited values", with the build contract's "reviewer override history" and "preserve originals and raw parsed values".

## Verified accomplishments
- **Storage (migration 12):**
  - `sheet_edits (cable_id, field, value, original, UNIQUE(cable_id, field))`. `field` is limited by a CHECK to description, quantity, from, to, cable_type, event, room, system and notes.
  - `sheet_edit_history`, append-only (triggers refuse UPDATE and DELETE). Each edit made, changed or removed is appended on save. A removal is stored with `value` NULL. Saving unchanged edits adds nothing.
  - `WorkspaceRecord.sheet_edits`; `ProjectStore::sheet_edit_history()`.
  - The sheet's values in `planned_cables` are never changed by an edit.
- **Core** (`ProjectWorkspace`):
  - `edit_sheet_value(cable_id, field, value)`. The value is trimmed. Editing back to the sheet's value removes the edit.
  - Refused: an unknown line or field, the cable id, the length (evidence only), and a value equal to the sheet's when there is no edit.
  - `revert_sheet_value(cable_id, field)`, refused when there is no edit.
  - `effective_planned()` (sheet + edits) is what the cable list (De/À), reconciliation and `trace_planned` (cable type) read.
  - A sheet update keeps every edit. The preview's `edits_affected` names each edit whose sheet value changes, for example "PJ-01 · quantité : modifié à la main en « 1 » ; la feuille passe de « 2 » à « 4 » (la modification est conservée)". `original` keeps the sheet value at the time of the edit.
- **DTO / desktop:** `SheetEditDto`; `SheetLineDto.edits`; `PullSheetPreviewDto.edits_affected` (serde default). Tauri `ws_edit_sheet_value`, `ws_revert_sheet_value`.
- **UI:**
  - The route details sheet block is now a `SheetValues` component. An edited value shows the edit, a "modifié" chip, "feuille : <sheet value>", "(« X » lors de la modification)" when the sheet has changed since, and × to restore.
  - The title counts the edits, and the block opens when there are any.
  - A form edits one field: select, input prefilled with the current value, "Modifier".
  - The sheet review lists the affected edits in an amber note.

## Decisions
- Edits are keyed by line id and field, stored apart from the sheet. A sheet update never overwrites or drops them, and an edit for a line that left the sheet is kept, like links.
- An edit is not dropped when a new sheet happens to carry the same value. It stays visible, and the operator removes it with ×.
- Cable id and sheet length are not editable. The id is the line's identity; the length is evidence only and never calculated.
- History is recorded on save, by comparing with the stored edits, so every path (edit, revert, edit back to the sheet value) is covered.

## Files changed
- crates/project-store/src/{lib,workspace}.rs, crates/project-store/tests/workspace.rs
- crates/app-dto/src/lib.rs
- crates/app-core/src/workspace.rs, crates/app-core/tests/reconciliation.rs
- apps/desktop-tauri/src-tauri/src/lib.rs
- apps/desktop-ui/src/{api,app,details,project_ui}.rs, style.css, tests/{render,workspace_ui}.rs

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: VERIFIED, 469 passed, 0 failed. New tests:
  - store: edits saved beside untouched sheet values; history of add, change and remove; history refuses UPDATE and DELETE; a non-editable field refused by the schema;
  - core: quantity and destination edits clear QUANTITY_MISMATCH and MISSING_ENDPOINT while the sheet values stay; the cable list shows the edited destination; every refusal; a sheet update names the affected edit and keeps it; editing back to the sheet value and revert; reopen; exact history;
  - UI: edited row, chip, sheet value then and now, revert, 9-field form, read-only without a project; the affected-edits note in the review;
  - command arguments.
- clippy `-D warnings` (workspace all targets, wasm32 `--features tauri`) and fmt: VERIFIED clean.
- Real Tauri window, synthetic drawing and 3-line sheet:
  - PJ-01 traced. Findings before: QUANTITY_MISMATCH (PJ-01 2 vs 1) and MISSING_ENDPOINT (MON-09).
  - Edited PJ-01 quantity to 1 and MON-09 destination to MON-09. Both findings cleared; the block showed "1 modifié feuille : 2" and "MON-09 modifié feuille : —"; the cable list showed À = MON-09.
  - A sheet update with PJ-01 quantity 4: the preview named the edit. After applying it showed "1 modifié feuille : 4 (« 2 » lors de la modification)".
  - × restored 4, and QUANTITY_MISMATCH came back. No alerts.
  - Screenshots: project files `cablepath/e2e-2026-11-28-pullsheet-edits/`.
- Windows: NOT RUN.

## Known issues
- The edit history is stored but not shown in the UI yet (store API only).
- The cable list does not mark an edited De/À; the route details do.
- Exports were not checked with edited values (NOT RUN); they have no "modifié" marker.

## Remaining §9 work
- Show the edit history (with dates) in route details, and mark edited values in exports.
- PDF extraction decision.
- Open questions for Mubeen: "default source/destination rules"; whether quantity multiplies lengths.

## Next step
Close §9 with the PDF decision (proposal for approval), then move to §10 (live takeoff).
