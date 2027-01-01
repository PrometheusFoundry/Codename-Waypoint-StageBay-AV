# Handoff: JSON takeoff export (slice 2 of cable IDs, routes and exports)

Owner: Claude (cloud session). Date: 2027-01-01.

## Scope
`ExportFormatDto::Json`, `cablepath_export::to_json`, schema `stagebay.takeoff` version 1:
summary, cables (with department and route type), exact results (contributions, stock,
findings, engine and catalog versions), validation list. Lengths are exact micrometres;
unresolved is `null`. Deterministic, no absolute paths. The show report refuses JSON.

## Files changed
crates/export (`json.rs`, `lib.rs`, `Cargo.toml`, test), app-dto, app-core (`workspace.rs`, `showfile.rs`), `Cargo.lock`.
Dependency: `serde_json` (MIT/Apache-2.0, offline, already used by app-dto and app-core; no new crate).

## Checks
- `cargo test -p cablepath-export`: PASSED (VERIFIED, cloud). `cargo check` app-core and desktop-ui tests: PASSED.
- Tauri build, Windows run, UI format picker: NOT RUN / not built (no Json button yet).

## Remaining
Override history and the five-length split are not in the JSON yet (they arrive with the five-length slice).
Next: cable ID rule (AUD-XLR-001).

## Storage & Cleanup Report
NOT RUN (cloud session, no measurement). Nothing removed; target/ kept.
