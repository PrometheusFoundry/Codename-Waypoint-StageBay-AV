# Handoff: pull sheet reading saved with the project (revamp stage 9e, spec §9)

- Owner: GIDEON (cloud session)
- Date: 2026-11-28
- Status: VERIFIED in the cloud (tests, clippy, wasm32, real Tauri window on Linux). Windows NOT RUN.
- Objective: a sheet mapped by hand (stage 9d) does not have to be mapped again for each update of the same template. Also records how the applied sheet was read (provenance).

## Verified accomplishments
- **Storage:** migration 11 adds `sheet_reading` (one row): worksheet, header line, header names, manual flag and the 11 column indexes (`CHECK` constraints; the three required columns are NOT NULL). `WorkspaceRecord.sheet_reading: Option<SheetReadingRecord>` is saved and loaded with the workspace. Saving a reading without the three required columns is refused and rolls back the whole save.
- **Core:**
  - `apply_pullsheet` saves the reading of the applied sheet: worksheet, header line, names, columns, and whether they were chosen by hand.
  - `preview_pullsheet_with` reuses the saved reading only when the operator chose nothing (no header line, no mapping, no `ignore_saved`) and the saved header line in the new file has exactly the saved names. The saved worksheet is used unless one is chosen.
  - When reused, the preview has `reused: true` and a `reading_note` naming the header line and whether columns were chosen by hand. A reused mapping needs no confirmation: it was confirmed when it was applied.
  - When the names differ, nothing is reused. The note says so, and columns are detected again as in 9d.
  - The manual flag is kept across reuse (it stays "choisies à la main" after re-applying).
- **DTO / desktop:** `SheetReadDto.ignore_saved`, `PullSheetPreviewDto.reused` and `.reading_note` (serde default); Tauri `ws_preview_pullsheet` takes `ignoreSaved`.
- **UI:** the review shows a green note "lecture de la feuille appliquée reprise : en-tête ligne 3, colonnes choisies à la main (mêmes noms de colonnes)" with "Détecter à nouveau", or an amber note when it was not reused. The column chip says "colonnes de la feuille appliquée".

## Decisions
- Reuse is keyed on the exact header names at the saved line, not on the file name or a fuzzy match. A changed template is detected again and the operator is told; nothing is applied blindly.
- The reading is saved only when a sheet is applied (a preview saves nothing), and it is replaced by the next applied sheet.
- The saved reading is not shown on the sheet card yet. It appears in the next review, which is where it matters.

## Files changed
- crates/project-store/src/{lib,workspace}.rs, crates/project-store/tests/workspace.rs
- crates/app-dto/src/lib.rs
- crates/app-core/src/workspace.rs, crates/app-core/tests/reconciliation.rs
- apps/desktop-tauri/src-tauri/src/lib.rs
- apps/desktop-ui/src/{api,project_ui}.rs, tests/workspace_ui.rs

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: VERIFIED, 466 passed, 0 failed. New tests:
  - reading saved, replaced, cleared; an invalid reading refused with the workspace untouched;
  - the full workspace round trip includes a reading;
  - core: hand-mapped sheet applied, project reopened, next revision reused (header 2, one line added, note "choisies à la main"), still manual after re-apply, `ignore_saved` detects again, another header not reused with "non reprise";
  - UI render of both notes, "Détecter à nouveau" and Apply available;
  - command arguments (`ignoreSaved`).
- Older projects migrate through migration 11 in the existing v8/v9 tests.
- clippy `-D warnings` (workspace all targets, wasm32 `--features tauri`) and fmt: VERIFIED clean.
- Real Tauri window, synthetic CSVs:
  - A sheet with 2 title lines and unknown names was mapped by hand (header line 3) and applied.
  - The project was reopened, then revision 4 of the same template was previewed: reused automatically (note, header line 3, 1 line added, Apply available).
  - "Détecter à nouveau" fell back to detection: header line 1, columns missing, Apply off.
  - Previewed again and applied: 3 lines.
  - A sheet with other names: "non reprise", columns recognised from the names.
  - No alerts. Screenshots: project files `cablepath/e2e-2026-11-28-pullsheet-reading/`.
- Windows: NOT RUN.

## Known issues
- One saved reading per project. Several different sheet templates in one project would alternate (the last applied wins).
- Merged cells still not tested.

## Remaining §9 work
- Manual edits kept beside the sheet's original values.
- PDF extraction decision.
- Open questions for Mubeen: "default source/destination rules"; whether quantity multiplies lengths.

## Next step
Stage 9f: manual edits to sheet values kept beside the original values (never overwriting them), shown in route details and the reconciliation.
