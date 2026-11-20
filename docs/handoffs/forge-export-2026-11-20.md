# FORGE handoff: DT-020 export (CSV / XLSX / PDF)

- **Owner:** FORGE (Sonnet), assigned by GIDEON. **Date:** 2026-11-20.
- **Branch:** `feat/export` (from `claude/project-thread-8wvmeg`, tip `2a93b9c`). Not pushed.
- **Status:** PARTIALLY VERIFIED (automated tests pass; no manual open in Excel / a PDF viewer, see Not run).

## Scope

New pure crate `crates/export` (`cablepath-export`): `to_csv`, `to_xlsx`, `to_pdf`
over `ProjectSnapshotDto` + `ExportMeta`. No file I/O, clock, network or randomness.
`format_feet_inches` moved to `cablepath_app_dto::units` (single implementation).

## Files changed

- Added: `crates/export/{Cargo.toml,src/lib.rs,src/csv.rs,src/xlsx.rs,src/pdf.rs,tests/export.rs}`,
  `crates/app-dto/src/units.rs`, this handoff.
- Edited: `Cargo.toml` (workspace member), `Cargo.lock`, `crates/app-dto/src/lib.rs` (`pub mod units;`),
  `apps/desktop-ui/src/format.rs` (`pub use cablepath_app_dto::units::format_feet_inches`;
  `feet_inches_exact` now calls `units::is_whole_sixteenth`). desktop-ui tests unchanged and passing.

## Decisions

- **Câble column = `route_id`** (stable id), not the label. Segments non mesurés = segment ids joined ` | `.
- **Stock** read only through `stock_lengths` / `stock_revision` / `stock_total_um` / `stock_text` in `lib.rs`
  (today 0 or 1 length). Several lengths: text cells `100' 0" + 50' 0"`, µm cell = checked sum.
- **Inputs are validated**: routes/results same length and same `route_id` per position, else
  `ExportError::SnapshotMismatch`; `generated_at` must start `YYYY-MM-DDThh:mm:ss`, else `InvalidGeneratedAt`.
- **CSV:** comma delimiter as specified. Injection guard prefixes `'` only to TEXT cells (ids, names, types, messages);
  computed ft-in and µm cells never. Text containing `"` (all ft-in values) is quoted per RFC 4180, so ft-in cells appear as `"84' 11 11/16"""`.
- **XLSX:** strings written as strings (never formulas), so no guard needed there. µm numbers above 2^53 would be written as text.
  Creation time = `meta.generated_at`; zip entry times are fixed by the library (byte-identical runs verified).
- **PDF:** WinAnsi; unsupported chars become `?`; octal escapes keep the file ASCII; Helvetica AFM widths (regular and bold),
  accents use the base letter width, other characters assumed 1000 (conservative). No `/CreationDate`. No trailing newline after `%%EOF`.
  Unresolved-route list in the summary is capped at 6 lines then points to the XLSX.
- Approval/draft/synthetic label is in the PDF header and the XLSX Info sheet. The CSV has no label (fixed header, rows only).

## Dependency (no `docs/dependencies.md` exists, so recorded here)

| Crate | Pin | Purpose | Licence | Offline | Maintenance cost |
|---|---|---|---|---|---|
| `rust_xlsxwriter` | `=0.94.0` (2026-02-28), `default-features = false` | write XLSX | MIT OR Apache-2.0 | pure Rust, no network | pulls `zip` 7.x (+ flate2, zopfli, indexmap, typed-path, crc32fast); 0.x API may change on upgrade |
| `zip` (dev only) | `=7.4.0`, deflate only | tests read the XLSX zip | MIT | tests only | same version already in the tree via rust_xlsxwriter |

PDF has no dependency.

## Checks and outcomes

- `cargo test --workspace --exclude cablepath-desktop-tauri`: VERIFIED, 249 passed, 0 failed (export: 14 integration + 3 unit; app-dto: 6 + 2 unit incl. new `units` golden test).
- `cargo clippy --workspace --exclude cablepath-desktop-tauri --all-targets -- -D warnings`: VERIFIED, clean (an empty `apps/desktop-ui/dist` was created for the run and removed).
- `cargo fmt --all --check`: VERIFIED, clean.
- Golden (hand-calculated, synthetic R-001): measured 18.4 m = 60' 4 7/16", required 25.9 m = 84' 11 11/16", stock 30 m = 98' 5 1/8".

## Known issues / risks

- French Excel splits CSV on `;` by default; a comma CSV opens as one column unless imported with comma. Spec says comma.
- ft-in text is rounded UP to 1/16 in with no up-arrow marker in exports (the µm columns are exact; the XLSX Info sheet says so).
- Cable list shows no cable label (only `route_id`).
- PDF widths for non-Latin-1 WinAnsi punctuation are estimates.

## Not run

- Opening the XLSX in Excel/LibreOffice and the PDF in a viewer (only structural tests). Tauri commands / UI buttons are not wired (out of scope). `cablepath-desktop-tauri` excluded as instructed.

## Remaining work

Wire export commands in the Tauri shell and save dialogs; supply `generated_at` and `approved` from the app; extend `stock_lengths` when the domain returns joined cables.

## Exact next step

GIDEON: review the diff, open the three outputs from `SyntheticProject` once in Excel and a PDF viewer, then wire `to_csv/to_xlsx/to_pdf` into the Tauri layer.
