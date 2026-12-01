# Handoff: bulk De/À editing from the takeoff (revamp stage 10c, spec §10)

- Owner: GIDEON (cloud session)
- Date: 2026-12-01
- Status: VERIFIED in the cloud (tests, clippy, wasm32, real Tauri window on Linux, synthetic data). Windows NOT RUN.
- Objective: spec §10 "Bulk source/destination editing", on top of 10a (bulk type, selection export) and 10b (grouping, inline type/notes).

## Verified accomplishments
- **Core** (`ProjectWorkspace::edit_sheet_values_many(ids, field, value)`):
  - Sets De (`from`) or À (`to`) on many pull sheet lines in one save. Each change is a 9f manual edit: the sheet's own value is kept, the edit sits beside it, the append-only edit history records it.
  - `value: None` puts the sheet's value back on the listed lines.
  - All or nothing. Refused for an empty selection, another field, or any id that is not a pull sheet line (a traced route's De/À come from the drawing; the ids are named). Lines already at the value are left alone; refused when no line would change ("rien à modifier" / "aucune modification à annuler").
  - Cable list, reconciliation and the 10b groups follow in the same state.
- **Tauri:** `ws_edit_sheet_values_many(cableIds, field, value|null)`.
- **UI** (bulk bar on the Takeoff page, only when a pull sheet is applied):
  - "Feuille de tirage" row: De/À select, value field, "Appliquer aux lignes", "Rétablir la feuille", and a line saying the sheet's value is kept.
  - A ticked cable that is not a sheet line is named in a note and both buttons are disabled.
  - Field and typed value live in `TakeoffCtl` (survive the screen rebuild after a save); the selection stays ticked.

## Decisions
- Only sheet lines take a bulk De/À. For a traced route, De/À are the drawing's endpoint TAGs; changing them means editing the route, not the sheet. Refused, not partial, like the bulk type (10a).
- Revert is per field on the selected lines; lines without an edit for that field are skipped.

## Files changed
- crates/app-core/src/workspace.rs, crates/app-core/tests/takeoff_sheet_bulk.rs (new)
- apps/desktop-tauri/src-tauri/src/lib.rs
- apps/desktop-ui/src/{api,app,takeoff}.rs, tests/takeoff_ends.rs (new)

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: VERIFIED, 497 passed, 0 failed. New:
  - core (2): À set on two lines (trimmed), sheet value kept beside the edit, groups follow, revert of one line, reopened, edit history rows exactly as made; every refusal (traced route named, empty, other field, nothing to change, nothing to revert) leaves state and saved project identical;
  - UI (2): the De/À row with its controls, the not-a-sheet-line note and disabled buttons, no row without a sheet; command arguments.
- clippy `-D warnings` (workspace all targets; wasm32 `--features tauri`) and fmt: VERIFIED clean.
- Real Tauri window (release build), synthetic venue DXF, 3 traced cables, synthetic inventory, `pull9.csv`:
  - ticked PJ-01 and MON-09, À = MON-09, applied: both show À MON-09, others unchanged, selection kept;
  - ticked C-001 too: note names C-001, both buttons disabled;
  - PJ-01 alone, "Rétablir la feuille": À back to PJ-01; again: "À : aucune modification à annuler sur ces lignes";
  - grouped by À: MON-09 (1), PJ-01 (2), SPK-L (2), SPK-R (1). No unexpected alerts.
  - Screenshots: project files `cablepath/e2e-2026-12-01-takeoff-bulk-ends/`.
- Windows: NOT RUN.

## Known issues
- Edited sheet values are not marked as edited in the takeoff table or exports (they are in the pull sheet review). Open since 9f.
- Bulk validation (§10) still waits on the §12 validation engine.
- No type label on the plan drawing yet (§10 "update the drawing labels").

## Remaining §10 work
- Bulk validation once §12 exists; drawing type labels; mark edited values in the takeoff and exports.

## Next step
§12 validation engine (severity, affected object, corrective action, link, resolve from panel), then bulk validation in the takeoff.
