# Handoff: LED wall labels (slice 4)

- Owner: GIDEON thread "Integrate ledwalltool into StageBay" (served by Sonnet 5.5, not the Opus 5.5 pin; no named specialist agent was invoked)
- Date: 2026-12-20
- Branch: `claude/ledwall-4-labels`, stacked on `claude/ledwall-3-geometry-cables`

## Scope
Port of ledwalltool `Labels` into `crates/ledwall/src/labels.rs`: sheet presets (µm), free-form templates, `{field}` fill, colour sources (screen, port, source, phase, fiber core), contrast text, CSV, five built-in templates. Records come from the cable schedule, so lengths still come only from the engine.

## Files changed
`crates/ledwall/src/labels.rs` (new), `lib.rs` (client/venue/designer/company/logo/template fields), `schedule.rs` (`sample_line`), `tests/slice4.rs` (10 tests), parity matrix row 25.

## Checks
- `cargo test -p cablepath-ledwall`: 51 passed (VERIFIED, Linux).
- `cargo clippy --all-targets -D warnings`, `cargo fmt --check`: clean (VERIFIED).
- NOT RUN: printing/PDF rendering (slice 6), visual compare with the Swift app (needs a Mac), Windows/macOS.

## Decisions
- Luminance uses f64 only to pick black or white text.
- Findings and notes are rendered to text here per `Lang`; the UI will use the same function.
- `too_many_arguments` allowed in labels.rs for the sheet-spec constructors that mirror printed tables.

## Remaining / next step
Slice 5: Video & LED workspace UI (designer, preview) fed by the shared project; slice 6: PDF/CSV exports.
