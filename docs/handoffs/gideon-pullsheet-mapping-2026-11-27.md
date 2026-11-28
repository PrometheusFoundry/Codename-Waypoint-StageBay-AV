# Handoff: pull sheet header line and manual column mapping (revamp stage 9d, spec §9)

- Owner: GIDEON (cloud session)
- Date: 2026-11-27
- Status: VERIFIED in the cloud (tests, clippy, wasm32, real Tauri window on Linux). Windows NOT RUN.
- Objective: implementation plan "CSV/XLSX: provide column mapping and preview ... ambiguous columns require confirmation" and "user mappings, no destructive auto-mapping". Covers the 9c known gaps (a title row above the header, a worksheet whose columns are not recognised).

## Verified accomplishments
- **Reader** (`cablepath_pullsheet`):
  - New `read(bytes, &ReadOptions { sheet, header_line, mapping })` for CSV and workbooks (detected by content). `parse` and `parse_workbook` keep their signatures and stay strict (missing columns are an error).
  - Header line: with no choice, the first of the first 10 non-blank lines whose names map the required columns. Lines above it (a title, a revision line) are skipped. The operator can name any line; a blank or absent line is refused (`ligne d'en-tête N introuvable`). Cell notes (dates, errors) above the header are dropped.
  - When no line maps, `read` still succeeds. It returns `missing` (what each required column may be called), `head` (the first lines as read) and no rows, so the operator can map by hand.
  - `ambiguous`: an automatic match where another unused column also has a name for the same field (e.g. "Item #" chosen, "Câble" possible too). A given mapping is never flagged.
  - An explicit mapping is checked: every column exists, and no column is used for two fields (`colonne B choisie pour origine et pour destination`).
  - `PullSheet` gains `header_line`, `head`, `missing` and `ambiguous`. `ColumnMapping::fields()` lists the fields with their French names.
- **Core** (`ProjectWorkspace`):
  - `preview_pullsheet_with(path, &SheetReadDto)`; the older preview calls delegate to it.
  - A preview with missing columns stages nothing (Apply says there is no preview).
  - Apply re-reads the registered copy with exactly the previewed worksheet, header line and mapping.
  - Apply is refused while an automatic mapping has unconfirmed ambiguities ("correspondance des colonnes à confirmer avant d'appliquer"). Confirming = previewing again with the mapping given.
- **DTO / desktop:** `SheetReadDto`, `SheetRawLineDto`. `PullSheetPreviewDto` gains `header_line`, `head` (cells cut to 60 characters for display), `missing` and `ambiguous` (all serde default). Tauri `ws_preview_pullsheet` takes `headerLine`.
- **UI** (sheet review):
  - "Ligne d'en-tête" select over the first lines ("ligne 3 · Ref | Start | End | Kind"), with "N ligne(s) au-dessus ignorée(s)". Changing it re-reads and maps from that line's names.
  - The mapping table is editable: one select per field ("colonne 2 (B) · Start"; required fields marked * and highlighted while unset), with the value from the first line under the header.
  - "Relire avec ces colonnes" (or "Confirmer ces colonnes" for ambiguities) re-previews with the mapping.
  - "Appliquer" is disabled while columns are missing, unconfirmed, or edited but not re-read, with the reason shown under it.
  - The worksheet picker now goes through the same call. Choosing a worksheet without known columns (e.g. "Notes") opens it for mapping instead of closing the review (fixes the 9c known issue).

## Decisions
- Header detection only looks at the first 10 lines and only accepts a line where all three required columns are found by name. Otherwise it shows line 1 and asks; nothing is guessed silently, and the chosen line is always shown.
- Ambiguity is confirmed by the operator choosing a mapping (even the same one). It is not stored as a separate "confirmed" flag.
- The mapping is not yet remembered for the next update of the same sheet (see remaining work).

## Files changed
- crates/pullsheet/src/lib.rs, crates/pullsheet/tests/header_mapping.rs (new)
- crates/app-dto/src/lib.rs
- crates/app-core/src/workspace.rs, crates/app-core/tests/reconciliation.rs
- apps/desktop-tauri/src-tauri/src/lib.rs
- apps/desktop-ui/src/{api,app,project_ui}.rs, style.css, tests/workspace_ui.rs
- docs/format-support-matrix.md

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: VERIFIED, 463 passed, 0 failed. New tests:
  - title skipped and same result through `parse`;
  - header line named, title line as header (missing listed), blank/absent line refused;
  - unknown names return the head, then a hand mapping reads the rows;
  - a column used twice refused with the exact message;
  - ambiguity messages, and none for a given mapping;
  - the "Notes" worksheet offered for mapping;
  - workspace flow: nothing staged when columns are missing, header line + hand mapping applied with sheet rows 3 and 4, apply refused until an ambiguity is confirmed;
  - UI render of the header select, the 11 selects, the missing note and the disabled Apply; the ambiguity note, "Confirmer ces colonnes" and the sample value;
  - command arguments (`headerLine`, `mapping`).
- clippy `-D warnings` (workspace all targets, and wasm32 `--features tauri`) and fmt: VERIFIED clean.
- Real Tauri window, synthetic CSVs:
  - A sheet with 2 title lines and unknown names (Ref/Start/End/Kind): opened with "colonnes à choisir", the header select listing lines 1 to 5, and Apply disabled with its reason.
  - Choosing line 3 showed "2 ligne(s) au-dessus ignorée(s)" and the four header names in the selects. Mapping A/B/C/D showed the sample values PJ-01, RACK-01, PJ-01 and SDI.
  - "Relire" gave 2 lines, marked "colonnes choisies à la main", and the sheet was applied.
  - A sheet with both "Câble" and "Item #": the ambiguity note appeared, Apply stayed disabled, and the button read "Confirmer ces colonnes". After choosing "Câble" and confirming, it applied.
  - Choosing a title line as the header listed the missing columns.
  - No alerts. Screenshots: project files `cablepath/e2e-2026-11-27-pullsheet-mapping/`.
- Windows: NOT RUN.

## Known issues
- The mapping is not saved with the project. Each sheet update with non-standard names must be mapped again.
- Merged cells are still not tested.

## Remaining §9 work
- Remember the last header line and mapping per project, and offer it on the next update (needs a small migration).
- Manual edits kept beside the sheet's original values.
- PDF extraction decision.
- Open questions for Mubeen: "default source/destination rules"; whether quantity multiplies lengths.

## Next step
Stage 9e: save the sheet mapping with the project and reuse it on update, then manual edits beside the original values.
