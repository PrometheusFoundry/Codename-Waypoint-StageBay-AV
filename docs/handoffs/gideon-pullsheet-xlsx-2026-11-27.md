# Handoff: Excel and OpenDocument pull sheets (revamp stage 9c, spec §9)

- Owner: GIDEON (cloud session)
- Date: 2026-11-27
- Status: VERIFIED in the cloud (tests, clippy, wasm32, real Tauri window on Linux). Windows NOT RUN. Real client workbooks NOT RUN (synthetic only).
- Objective: spec §9 "XLSX" pull sheets, through the same staged preview, diff, apply and reconciliation as CSV.

## Decision
- ADR-0005: read workbooks with `calamine =0.38.0`. **Accepted by Mubeen on 2026-11-27** (decision card "Use calamine"). The ADR records purpose, licenses (all permissive, 51 transitive crates), offline behaviour (pure parser, no network, no `unsafe` in calamine itself) and maintenance cost (a second `zip` version and about ten small crates).

## Verified accomplishments
- `cablepath_pullsheet`:
  - `parse_workbook(bytes, sheet, mapping)` reads one worksheet (the first visible by default) of .xlsx/.xlsm/.xlsb/.xls/.ods.
  - `is_workbook(bytes)` detects a ZIP or OLE header; the format comes from the content, not the file name.
  - Cells become text exactly: whole numbers without a decimal, other numbers in the shortest exact form, booleans `VRAI`/`FAUX`.
  - Excel dates are kept as their serial number (ODS: ISO text). Error cells (`#DIV/0!`..., including ODS's text errors) are kept as written. Both are flagged with the cell (`cellule G2 : ...`).
  - Formulas are never evaluated: the value the file saved is read.
  - Rows keep their worksheet row number, so "ligne N" points at the same row in Excel. Blank rows are skipped.
  - Limits: 20 000 rows, 256 columns. The revision hash covers the bytes and the worksheet name.
  - CSV and workbook share one parser after reading (`parse_records`). `PullSheet.delimiter` is now `Option<char>`; `sheet` and `sheets` are new.
- Workspace: `preview_pullsheet` accepts .csv/.txt/.xlsx/.xlsm/.xlsb/.xls/.ods. The new `preview_pullsheet_sheet(path, mapping, sheet)` picks a worksheet. Apply re-reads the registered copy with the same worksheet and mapping; a changed file is still refused.
- DTO: `PullSheetPreviewDto.sheet` and `.sheets` (serde default); the DTO now derives `Default`.
- Desktop: Tauri `ws_preview_pullsheet` takes an optional `sheet`. The review shows "Excel (.xlsx) · feuille « Tirage » · N ligne(s)" and, when the file has several worksheets, a "Feuille de calcul" picker that re-previews.
- Build: `#![recursion_limit = "512"]` added to the desktop-ui binary and test crates (the library already had it). The new review view pushed a deep Leptos view type past the default limit in those crates only.

## Files changed
- Cargo.lock, crates/pullsheet/{Cargo.toml,src/lib.rs}, crates/pullsheet/tests/{pullsheet,workbook (new)}.rs, crates/pullsheet/tests/fixtures/synthetic-pull.{xlsx,xls,ods} (new, synthetic)
- scripts/fixtures/make_pullsheet_workbooks.py (new; regenerates the fixtures with openpyxl + LibreOffice)
- crates/app-dto/src/lib.rs, crates/app-core/src/workspace.rs, crates/app-core/tests/reconciliation.rs
- apps/desktop-tauri/src-tauri/src/lib.rs
- apps/desktop-ui/src/{api,app,main,project_ui}.rs, apps/desktop-ui/tests/*.rs (recursion limit; workspace_ui tests)
- docs/decisions/ADR-0005-xlsx-pull-sheets.md (new), docs/format-support-matrix.md

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: VERIFIED, 454 passed, 0 failed. New tests: the same workbook as .xlsx, .xls and .ods reads to identical lines, row numbers and flags; worksheet choice and its own revision; a worksheet without the required columns; an unknown worksheet; text and truncated files refused; the workspace flow (preview, switch worksheet, apply, reconciliation of "1.5" and "#DIV/0!" as unreadable quantities, unchanged on re-preview, a changed file refused, a .pdf path refused); the review render with and without the picker; command arguments.
- clippy `-D warnings` (workspace and wasm32 `--features tauri`) and fmt: VERIFIED clean.
- Fixtures: creator metadata is only "openpyxl"/LibreOffice; no personal data.
- Real Tauri window, synthetic data: a .dxf path refused with the accepted types named; .xls, .ods and .xlsx each previewed as 5 lines with the same 3 flags; the picker listed Tirage/Notes/Résumé; Résumé gave 1 line; Notes was refused naming the missing columns; back to Tirage, applied 5 lines; the Rapprochement panel showed the 2 unreadable quantities and the missing endpoint. No alerts. Screenshots: project files `cablepath/e2e-2026-11-27-pullsheet-xlsx/`.
- Windows: NOT RUN.

## Known issues
- After a worksheet is refused (e.g. "Notes"), the review closes, so the picker disappears; "Prévisualiser" re-reads the first worksheet. Keeping the picker on error would be friendlier.
- Merged cells and a title row above the header are not tested. A title row makes column detection fail, with an error naming the missing columns. The manual mapping UI (still to come) is the fallback.
- XLSB is accepted but has no fixture.

## Remaining §9 work
Manual edits kept beside the sheet's original values; a column-mapping UI (also the answer to title rows); a PDF decision. Open questions: "default source/destination rules", and whether quantity multiplies lengths.

## Next step
Stage 9d: column-mapping UI (choose the header row and map columns by hand), which also covers sheets with a title row.
