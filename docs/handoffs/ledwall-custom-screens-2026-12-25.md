# Handoff: LED wall rebuild, custom projection screens (slice 4b, part 1), 2026-12-25

- Owner: Claude (Sonnet 5.5). No named subagents invoked. Skills: none invoked.
- Scope: free-size projection screens on the Video & LED page. NOT in ledwalltool; added for StageBay at the user's request.

## Changes
- `crates/ledwall/src/screen.rs` (new): `Screen` (name, physical width and height as `Length`, pixel size, optional comp placement), validation limits (100 m, 65536 px), aspect in lowest terms, pitch, aspect presets, `height_for_aspect`. `LedProject.screens` (`serde(default)`, so older project files load; no migration, the LED project is one JSON document).
- `comp_edit.rs`: screens are drawn in the comp (dashed, with name, pixels, aspect and position), drag with the same toolbar, hide or show in the Walls menu, included in Fit to walls, the outside warning, the mask (transparent, like a wall) and the slices CSV (rows with no processor or output). Stage layout puts unplaced screens to the right of the walls.
- `ledwall_ui.rs`, `ledwall.css`: "Custom screens" list with delete and an "Add a screen" form (size in the project's units, resolution, aspect helper).

## Checks
- VERIFIED (Linux): new crate tests (screen validation, comp placement, move, hide, CSV, mask), serde round trip and older file without `screens`, full `cablepath-ledwall` suite, app-core `led_project` tests, desktop-ui `i18n` and `ledwall_ui` tests. Chromium against the real core: add two screens, validation error, Fit, drag in the comp.
- NOT RUN: Tauri window, Windows, macOS, touch input, workspace clippy, full desktop-ui suite.

## Known limits
- Screens do not appear in the bottom Slices tab, rigging, power or the drawing set (CSV and mask only).
- No edit of an existing screen, only delete and add again.
- The add form closes after each add (the column redraws).

## Next step
Rest of slice 4b: Add menu, status bar, hand-wiring and panel painting, distro strip.

## Storage & Cleanup Report
- Disk before session: 17 GB used of 252 GB (`df`). After: about 17 GB used. Storage recovered: none; build artifacts removed: none.
- Remaining oversized directories: `target/debug` about 5.7 GB (over the 5 GB flag), `target` total under 10 GB.
- Skipped: `cargo clean` (not justified). Recommended: delete stale test binaries in `target/debug/deps` if space runs short.
