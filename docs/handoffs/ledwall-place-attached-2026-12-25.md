# LED wall: place attached walls on the processor canvas

- Owner: LED wall rebuild thread
- Date: 2026-12-25
- Scope: follow-up to the Add header and wings handoff (ledwall-add-attached-2026-12-25.md). A new header or wing is now placed on its processor's canvas, like ledwalltool's placeCanvas.

## Files changed
- `crates/ledwall/src/canvas.rs`: `place_wall` puts one wall's windows at the lowest, then leftmost free spot without moving other walls.
- `crates/ledwall/src/attach_edit.rs`: `add_attached` calls it; the test now checks no overlap on the processor.

## Checks
- VERIFIED (Linux): `attach_edit` test; Chromium run against the real core: the three "shares canvas pixels" warnings seen after adding a header and a wing are gone. Screenshots: project files `ledwall-rebuild/slice4f`.
- NOT RUN: Tauri window, Windows, macOS, desktop-ui test suites this slice (no UI code changed), workspace clippy.

## Storage & Cleanup Report
- Disk before and after: about 19 GB used of 252 GB; nothing recovered, nothing removed.
- Remaining oversized: `target/debug` about 8 GB (over the 5 GB flag). `cargo clean` skipped, not justified.
