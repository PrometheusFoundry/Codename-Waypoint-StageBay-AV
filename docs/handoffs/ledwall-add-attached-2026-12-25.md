# LED wall Add header and wings handoff

- Owner: LED wall rebuild thread
- Date: 2026-12-25
- Scope: slice 4e, the sidebar Add menu of ledwalltool (MIT, Copyright (c) 2026 Sam Anderson): Add header on top, Add left wing, Add right wing. The status bar already existed.

## Files changed
- `crates/ledwall/src/attach_edit.rs` (new, pure): `add_attached(project, parent, edge)`. Header: parent's width, 2 rows, flown, 0 degrees. Wing: 4 columns, parent's height, 90 degrees. Both take the parent's panel type and processor.
- `crates/ledwall/src/lib.rs`, `apps/desktop-ui/src/ledwall_ui.rs` (three buttons under the wall list, new wall selected), `apps/desktop-ui/src/i18n_en.rs`, parity matrix row 26.

## Checks
- VERIFIED (Linux): `attach_edit` test, desktop-ui `i18n` 7 and `ledwall_ui` 7, wasm build, Chromium run against the real core: header on IMAG Left, wing on IMAG Left, both appear in the list, Comp and Checks.
- NOT RUN: Tauri window, Windows, macOS, comparison with the Swift app, workspace clippy, full desktop-ui suite.

## Known issues
- New walls are not placed on the processor canvas (upstream places them): the planner warns "shares canvas pixels" until Auto-pack is run on the Processor map. Next step: place the new wall in free canvas space.
- Add input and Add panel pickers of upstream's Add menu are PLANNED (inputs and panels already have forms in the sidebar).

## Storage & Cleanup Report
- Disk space before session: 19 GB used of 252 GB; after: see df at hand-off (about 19 GB used).
- Storage recovered: none. Build artifacts removed: none.
- Remaining oversized directories: `target/debug` about 8 GB (over the 5 GB flag).
- Skipped: `cargo clean` (not justified).
- Recommended: remove `target/debug/incremental` if disk gets tight.
