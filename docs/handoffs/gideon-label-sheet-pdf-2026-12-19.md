# Handoff: label sheet PDF (stage 3b) — 2026-12-19
Owner: GIDEON (Sonnet, direct). Scope: `cablepath_export::label_sheet_pdf(records, sheet, start_slot, title)` writes a PDF of cable labels (cable bold, from > to, length and type) on an Avery layout, using the existing hand-written PDF writer. The PDF object assembly was moved into a shared `assemble` fn; `to_pdf` output is unchanged (its 19 tests pass).
Checks: `cargo test -p cablepath-export` pass; clippy `-D warnings` clean.
NOT RUN: printing a sheet and measuring it (Avery sizes UNVERIFIED), a PDF viewer check, any UI.
Next (3c): a UI action "Étiquettes" in the takeoff (sheet choice, copies, start slot) and a Tauri command that saves the PDF.
