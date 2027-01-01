# Handoff: route types (slice 1 of cable IDs, routes and exports)

Owner: Claude (cloud session). Date: 2027-01-01.

## Scope
Route type per traced route: domain value check, migration 51, workspace
setter `set_route_type_many`, `RouteSummary.route_type`, Tauri command
`ws_set_route_type_many`. No UI screen yet (the navigation thread owns new screens).

## Files changed
project-store (`route_type.rs`, `lib.rs`, `workspace.rs`), app-core (`plan.rs`,
`workspace.rs`, `lib.rs`), app-dto, desktop-tauri command, test literals,
schema-rewind tests, ADR-0022, `tests/route_types.rs`.
`cargo fmt` also reformatted a few nearby hunks in touched files.

## Checks
- `cargo test -p cablepath-project-store -p cablepath-app-core -p cablepath-export`: PASSED (VERIFIED, cloud).
- `cargo check -p cablepath-desktop-ui --tests`: PASSED.
- Tauri crate build, clippy, Windows run: NOT RUN.

## Known issues / remaining
No setter in the UI; not in exports yet. Next: JSON export, then cable ID rule (migration 52 or next free).

## Storage & Cleanup Report
Disk space before/after, storage recovered: NOT RUN (cloud session, measurement not taken). Build artifacts removed: none. Remaining oversized directories: UNVERIFIED. Cleanup skipped: all (target/ kept for cache). Recommended: none.
