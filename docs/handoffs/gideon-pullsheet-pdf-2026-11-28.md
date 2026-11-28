# Handoff: text PDF pull sheets (revamp stage 9g, spec §9, ADR-0006)

- Owner: GIDEON (cloud session)
- Date: 2026-11-28
- Status: VERIFIED in the cloud on synthetic PDFs (tests, clippy, wasm32, real Tauri window on Linux). **Experimental**: no real client PDF tested. Windows NOT RUN.
- Objective: spec §9 lists PDF among pull sheet formats. Mubeen accepted ADR-0006 (pdf-extract) on 2026-11-28.

## Verified accomplishments
- **Dependency:** `pdf-extract = "=0.12.1"` in `crates/pullsheet` (MIT, pure Rust, on `lopdf`). Purpose, licence tree, offline behaviour and maintenance cost are in ADR-0006.
- **Reader** (`crates/pullsheet/src/pdf.rs`):
  - `pdf_chars` collects each visible character with its page, position, width and font size. It runs behind `catch_unwind`: a panic in pdf-extract becomes "PDF illisible (structure non prise en charge)".
  - An empty user password is decrypted; any other password is refused. More than 50 pages is refused. No text at all is refused as a scan.
  - `pdf_lines` groups characters on the same baseline (within half the font size), pages in order, top to bottom. Lines are numbered through the whole document.
  - Columns start at the header characters (a gap wider than 0.4 × font size starts a column). Each character goes to the column whose start is at or left of it, so a right-aligned "12" stays apart from "RACK-01".
  - The header line is found among the first 10 lines as for CSV, or chosen by the operator. A line equal to the header later on is skipped and noted ("page 2 : en-tête répété, ignoré").
- **`read()`** dispatches on `%PDF-` (`is_pdf`). Format shown as "PDF (texte)", no delimiter, no worksheet.
  - Every issue is prefixed with its page.
  - A page after the header's page where no line gives a cable id, an origin and a destination together is left out whole and named: "page 2 : aucune ligne avec n° de câble, origine et destination (tableau coupé en largeur ?) : page ignorée". Its text is never read as cable ids.
- **Core:** `.pdf` accepted by `preview_pullsheet_with`; refusal message names it. Everything after the rows is unchanged: staged preview, mapping, confirmation, apply, saved reading (9e), manual edits (9f), reconciliation.
- **UI:** the review's source line shows only the format for a PDF ("PS-… · PDF (texte) · 5 ligne(s)"); the path placeholder names .pdf.

## Decisions
- Split-in-width detection is by content (no complete id/origin/destination line on the page), not by a repeated header: most PDFs print the header once. A real continuation page where every line lacks an origin or destination would also be left out; it is named, never silent.
- Lines above the header, footers and page headers are not removed by position: they become "ligne sans n° de câble : ignorée" issues, as for CSV.
- Wrapped cells (text on two lines) are not joined. The second line is reported; the operator fixes the value with a manual edit.

## Files changed
- crates/pullsheet/{Cargo.toml, src/lib.rs, src/pdf.rs (new), tests/pdf.rs (new), tests/fixtures/synthetic-pull{,-split,-scan,-locked}.pdf (new)}
- scripts/fixtures/make_pullsheet_pdf.py (new; reportlab + pypdf, synthetic)
- crates/app-core/src/workspace.rs, crates/app-core/tests/reconciliation.rs
- apps/desktop-ui/src/project_ui.rs, apps/desktop-ui/tests/workspace_ui.rs
- docs/decisions/ADR-0006-pdf-pull-sheets.md (Accepted), docs/format-support-matrix.md (Experimental)
- Cargo.lock, .gitignore (synthetic fixture exceptions)

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: VERIFIED, 476 passed, 0 failed. New tests:
  - pullsheet: the 2-page sheet reads to its 5 lines with exact cells (title skipped, header on line 2, right-aligned quantity, empty destination kept empty); page-prefixed issues for footers, the repeated header and the empty destination; same revision on re-read;
  - a page cut in width is named and its words are not cable ids;
  - scan, password, three truncations and a garbled file are refused, none panics;
  - header line 1 lists missing columns; a hand mapping (origin and destination swapped) is applied as given;
  - `is_pdf` only for PDF bytes;
  - core: PDF staged, nothing applied before review, applied with PDF line numbers, MISSING_ENDPOINT for MON-09, a manual edit beside the PDF value, reopen + same file = unchanged and saved reading reused, a truncated PDF refused with nothing staged;
  - UI: the PDF source line without "encodage"/"séparateur".
- clippy `-D warnings` (workspace all targets; wasm32 `--features tauri`) and fmt: VERIFIED clean.
- Real Tauri window (release build), synthetic files:
  - scan → "PDF sans texte (scan ?)…"; password → "PDF protégé par mot de passe…";
  - split → 3 lines plus the page-2 note;
  - 2-page sheet → header line 2 (1 line above ignored), columns recognised, 4 page-named issues, 5 added; applied: 5 planned cables, MISSING_ENDPOINT MON-09 (ligne 5);
  - same PDF again → "lecture de la feuille appliquée reprise : en-tête ligne 2", "aucun changement". No alerts.
  - Screenshots: project files `cablepath/e2e-2026-11-28-pullsheet-pdf/`.
- Fresh-clone check: `.gitignore` (`*.pdf`, `*.xlsx`, `*.xls`) had kept the synthetic fixtures out of git, including the Excel ones from ADR-0005, so a fresh clone could not compile `workbook.rs` or the core xlsx test. Narrow exceptions added for `crates/pullsheet/tests/fixtures/synthetic-pull*`; a `git archive` export of the commit then passed `cargo test -p cablepath-pullsheet -p cablepath-app-core`.
- Windows: NOT RUN. Real client PDF: NOT RUN (needs an authorised, sanitised sample on the PC; never committed).

## Known issues
- Only reportlab-made PDFs tested. Client PDFs from Excel, AutoCAD or web exports may place characters differently (ligatures, rotated text, text drawn as glyph paths = no text).
- A bold title wider than the columns is split across columns in the review's line list (cosmetic; the line is skipped).
- Header cells on two lines are not supported: choose a header line and map by hand.
- pdf-extract prints its panic message to stderr before the guard catches it.

## Remaining §9 work
- Show the edit history in route details; mark edited values in exports.
- Open questions for Mubeen: "default source/destination rules"; whether quantity multiplies lengths.

## Next step
Mubeen tests one authorised real PDF pull sheet on the PC (review only, nothing committed). Then §10 (live takeoff).
