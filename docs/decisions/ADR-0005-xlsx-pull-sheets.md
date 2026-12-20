# ADR-0005: Reading Excel pull sheets with `calamine`

- Status: **Accepted** by Mubeen on 2026-11-27 (decision card: "Use calamine")
- Date: 2026-11-27
- Deciders: Mubeen (approval); GIDEON (proposal and checks)

## Context

Spec §9 asks for XLSX pull sheets. Today only CSV/TXT can be imported:
`cablepath_pullsheet::read_table` decodes text, finds the delimiter and
returns `(line, cells)` rows. The rest of the pipeline (header detection,
column mapping, staged preview, diff, apply, reconciliation) works on those
rows. `docs/format-support-matrix.md` already lists `calamine` as the
**candidate** XLSX/XLS reader.

The build contract requires each new dependency's purpose, license, offline
behaviour and maintenance cost to be documented.

## Options

1. **`calamine` 0.38.0** (recommended). It is a read-only spreadsheet reader
   in pure Rust and reads `.xlsx`, `.xlsm`, `.xls` (old binary), `.xlsb` and
   `.ods`.
2. **Our own minimal XLSX reader** on `zip` + `quick-xml`, which are already
   in the dependency tree (through `rust_xlsxwriter` and Tauri). It would be
   about 250 lines reading the first sheet, shared strings and inline
   strings. It needs no new crates, but we would own every edge case (number
   formats, dates, rich text, `.xls`) and its fixtures. It cannot read `.xls`.
3. **CSV only.** Operators save the sheet as CSV from Excel. No new code, but
   one manual step on every update, which is error-prone in a live show.

## Decision

Option 1. Adopt `calamine = "=0.38.0"` (exact pin) with default features
(none; no `chrono`), in `crates/pullsheet` only.

- **Purpose:** read the cells of one worksheet of an Excel or OpenDocument
  pull sheet as text, and feed them to the existing pipeline as rows. All
  mapping, review and apply rules stay as they are.
- **License:** MIT. Its 51 transitive crates are MIT, Apache-2.0, Zlib,
  Unlicense, BSD-3-Clause (part of `encoding_rs`, already used), CC0/MIT-0
  or Unicode-3.0, each in OR with MIT/Apache where dual. `r-efi` offers
  MIT OR Apache-2.0 OR LGPL; we take MIT. No copyleft-only crate.
- **Offline behaviour:** a pure file parser. No network, no telemetry, no
  external process. `calamine`'s own source has no `unsafe`.
- **Maintenance cost:** an active, widely used crate (tafia/calamine,
  frequent releases, MSRV 1.88; our toolchain is newer). It adds a second
  `zip` version (9.x beside 7.x from `rust_xlsxwriter`) and about ten new
  small crates (`atoi_simd`, `codepage`, `fast-float2`, `zlib-rs`...).
  Upgrades are explicit, because the version is pinned.

## How it is used (rules that stay true)

- The file is **data, never instructions**. Formulas are never evaluated:
  the value the spreadsheet saved is read as saved. A formula with no saved
  value reads as an empty cell.
- Each cell is turned into text exactly. Whole numbers are written without a
  decimal (`2`, not `2.0`). Other numbers keep the shortest exact form.
  Excel dates are kept as the stored serial number (OpenDocument dates as
  their ISO text), flagged in the preview with the cell (`G2`), and never
  converted. Booleans are written as `VRAI`/`FAUX`. Error cells (`#DIV/0!`,
  `#N/A`...) are kept as written and flagged.
- The first visible worksheet is used unless the operator picks another one.
  The preview names the worksheet that was read and offers the others.
- Limits match CSV: 16 MB file and 20 000 rows, plus 256 columns.
- The format is detected from the file's content (ZIP or OLE header), not its
  name; the revision hash covers the bytes and the worksheet name.
- Lines keep their Excel row number (1-based), so a finding still says
  "ligne N" and points at the same row in Excel.
- The original file is registered as a read-only copy, as for CSV.

## Consequences

- One reader for XLSX/XLS/ODS, behind the same staged preview and diff.
- `docs/format-support-matrix.md` moves XLSX/XLS from Candidate to
  Demonstrated only for the synthetic fixtures that tests cover.
- PDF stays out of scope for now: it is a separate decision.

## Amendment 2026-12-20: pin raised to `calamine =0.39.0`

- Why: RUSTSEC-2026-0628 affects 0.38.0 (fixed in 0.39.0) and the reader opens
  user-supplied .xls/.xlsb/.ods files. Found by the security audit
  (`docs/handoffs/gideon-security-audit-2026-12-20.md`).
- Same license (MIT), still pure Rust, no network. One new transitive crate:
  `cfb` 0.16.0 (OLE container reader, used for .xls).
- Still an exact pin. Checks: `cargo audit` no longer lists calamine;
  pullsheet and app-core tests pass (127 tests, 30 suites).
- Status: PROPOSED, AWAITING USER APPROVAL (draft PR; never merged by the agent).
