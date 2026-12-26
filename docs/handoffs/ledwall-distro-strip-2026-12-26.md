# LED wall: distro strip on the 2D map

- Owner: LED wall rebuild thread
- Date: 2026-12-26
- Scope: ledwalltool's distro strip (MIT, Copyright (c) 2026 Sam Anderson): on the Data layer, a strip above the wall with a chip per distro or converter the port cables leave from, a circle per port over its first column with the port number, and the cable length below it.

## Files changed
- `crates/ledwall/src/map_svg.rs`: strip built from `schedule::cables` (Ethernet data cables of this wall with a start panel), source colours from the equipment table, lengths in the project's units (only when cable lengths are on). The Data layer grows 46 units at the top when there is a strip. Test: one circle per port cable, none on the Power layer.
- Parity matrix row 26.

## Known issues
- On a wall split across processors, chips of different distros interleave along the wall and their names can overlap. UNVERIFIED how upstream spaces them.
- Fiber, backfeed and trunk cables are not drawn in the strip.
- The strip is on the 2D map only; the drawing set (PDF) already has its own sheets.

## Checks
- VERIFIED (Linux): `map_svg` tests (5, including the strip); desktop-ui `i18n` 7 and `ledwall_ui` 7; Chromium run against the real core: Center wall shows the chips, circles with port numbers and lengths. Screenshots: `ledwall-rebuild/slice4k`.
- NOT RUN: Tauri window, Windows, macOS, Swift app comparison, workspace clippy.

## Storage & Cleanup Report
- Disk: about 19 GB used of 252 GB before and after; nothing recovered or removed.
- Remaining oversized: `target/debug` about 8 GB (over the 5 GB flag); `cargo clean` skipped, not justified.
