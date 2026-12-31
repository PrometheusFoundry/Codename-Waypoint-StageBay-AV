# ADR-0006: Reading PDF pull sheets

- Status: **ACCEPTED** by Mubeen on 2026-11-28 (decision card: "Use pdf-extract"), as experimental support
- Date: 2026-11-28
- Deciders: Mubeen (approval); GIDEON (proposal and checks)

## Context

Spec §9 lists PDF among the pull sheet formats. CSV, TXT and workbooks
(ADR-0005) already go through one pipeline: header line, column mapping
(9d), staged preview, diff, apply, saved reading (9e), manual edits (9f),
reconciliation. `docs/format-support-matrix.md` lists "PDF pull sheet
(text)" as **Candidate** ("table reconstruction is fragile; require
review") and "PDF pull sheet (scan)" as manual only (no OCR in v1).

A PDF has no rows or columns: only characters at positions on a page. A
table has to be rebuilt from those positions. The build contract requires
each new dependency's purpose, license, offline behaviour and maintenance
cost to be documented, and nothing to be guessed silently.

## Options

1. **`pdf-extract` 0.12.1** (recommended). Pure Rust, MIT, built on
   `lopdf`. Gives each character with its position and size on the page.
2. **`pdfium-render` + the PDFium native library** (Chrome's PDF engine,
   BSD-3/Apache-2.0). More robust parsing, and it could later serve PDF
   floor plans too (the matrix already names it for PDF drawings). But
   the app would ship a native library per platform (about 8 MB on Linux),
   with its own version pin and binary provenance.
3. **No PDF import.** The operator asks for the Excel or CSV version, or
   enters lines by hand. Excel import now handles title rows, hand mapping
   and saved readings, so this is a workable fallback.

## Evidence (cloud, synthetic data only)

- **`pdf-extract` prototype:**
  - Input: a 3-line synthetic sheet (10 columns) saved to PDF by LibreOffice.
  - Lines were grouped by baseline, and columns were set from the header words' positions. Every cell of the 9 columns on page 1 came back exactly: "Projecteur salle 517", a right-aligned "1" next to "RACK-01", and an empty destination.
  - What it showed:
    - Page headers and footers ("pull", "Page 1") become lines without a cable id. The existing rule reports them and leaves them out.
    - LibreOffice moved the 10th column (Notes) to a second page. A table split across pages *horizontally* cannot be put back together reliably.
    - Characters only, no table structure: word grouping by gaps alone merged "1" and "RACK-01". Assigning each character to a column by the header positions fixes it.
- **`pdf-extract` dependency tree:** 62 crates (normal edges), of which 26 are new to this workspace (32 counting new versions), e.g. `lopdf`, `nom`, `cff-parser`, `ttf-parser`, and crypto crates (`aes`, `cbc`, `md-5`) pulled in by `lopdf`. All permissive licences: MIT/Apache-2.0, Zlib, BSD-3-Clause (part of `encoding_rs`, already used), Unicode-3.0, Unlicense. `r-efi` is MIT OR Apache-2.0 OR LGPL; we take MIT. No copyleft-only crate.
- **`pdf-extract` code:** no `unsafe`, but about 100 `unwrap`/`panic!` sites. A malformed PDF can panic, so the reader must run behind `catch_unwind` and turn a panic into a refusal.
- **PDFium:** NOT prototyped. Loading a downloaded native library was blocked in the cloud sandbox. It needs explicit approval, and its binary would have to be pinned and checked.

## Decision

Option 1, as **experimental** support for text PDFs, always through the
staged review.

- **Purpose:** rebuild the rows and columns of a text PDF pull sheet and feed them to the existing pipeline. The header line, mapping, review, diff, saved reading and edits all apply unchanged.
- **License:** MIT (tree above).
- **Offline behaviour:** a pure file parser. No network, no telemetry, no external process.
- **Maintenance cost:** a small crate with a pinned exact version (`=0.12.1`), plus 26 crates new to the workspace (`lopdf` among them, which a PDF drawing adapter could reuse). Upgrades are explicit.

## Rules

- **Data, never instructions.** No JavaScript, forms or links are acted on. An encrypted PDF that opens without a password (empty user password, permissions only) is read; any other password is refused.
- **Text PDFs only.** A page with no text (a scan) is refused with "PDF sans texte (scan) : saisissez les lignes ou demandez le fichier Excel". No OCR.
- **Lines:** characters with the same baseline (within half the font size) form a line, in page order. Lines are numbered from 1 through the whole document, and every issue starts with its page, for example "ligne 5 : page 1 : câble MON-09 : origine ou destination vide". The line number is kept as the sheet row (source reference) and shown in findings.
- **Columns:** they start at the header words (the header line is found or chosen as in 9d). Each character goes to the column whose start is at or left of it. The mapping, ambiguity confirmation and saved reading work as for CSV.
- **Not guessed:**
  - Lines without a cable id (page headers, footers, a wrapped second line of a cell) are reported and left out.
  - A wrapped cell is fixed with a manual edit (9f).
  - A table split across pages horizontally: a page after the header's page where no line gives a cable id, an origin and a destination together is left out whole and named ("page 2 : aucune ligne avec n° de câble, origine et destination (tableau coupé en largeur ?) : page ignorée"). Its text is never read as cable ids.
  - Header lines repeated on later pages are recognised and skipped.
- **Limits:** 16 MB, 150 pages (was 50; a real 56-page pull sheet was refused, 2026-12-31), 20 000 lines. A panic inside the reader becomes "PDF illisible" and nothing is staged.
- **Provenance:** the original file is registered as a read-only copy, as for CSV. The revision hash covers the bytes.
- **Status:** `docs/format-support-matrix.md` moves to **Experimental**, demonstrated on synthetic fixtures only, until an authorised real pull sheet PDF is tested on the PC.

## Implementation (stage 9g)

- `crates/pullsheet/src/pdf.rs` (reader), `read()` dispatches on `%PDF-`; fixtures from `scripts/fixtures/make_pullsheet_pdf.py` (reportlab, synthetic).
- The 20 000-line limit is the existing `MAX_ROWS`; the 16 MB limit is the existing file check in the core.
- Handoff: `docs/handoffs/gideon-pullsheet-pdf-2026-11-28.md`.

## Consequences

- Operators can import a client's PDF pull sheet with the same review as Excel. What can't be read is reported, never invented.
- Some PDFs (scans, horizontally split tables, heavily styled layouts) will still need Excel or manual entry.
- If PDF floor plans later need PDFium, the pull sheet reader can be moved to it behind the same adapter. The pipeline after the rows does not change.
