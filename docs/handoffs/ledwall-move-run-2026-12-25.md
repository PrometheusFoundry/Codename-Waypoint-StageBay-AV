# LED wall: move a data run to another processor

- Owner: LED wall rebuild thread
- Date: 2026-12-25
- Scope: ledwalltool's "move run to processor" (MIT, Copyright (c) 2026 Sam Anderson). StageBay assigns panels to processors through wall zones, so moving a run hands its panels to that processor's zone (same as painting).

## Files changed
- `apps/desktop-ui/src/ledwall_ui.rs`: a "Move run to" selector on the Data layer toolbar, enabled when a run chip is selected; calls `Wall::assign` with the run's panels.
- `apps/desktop-ui/src/i18n_en.rs`, parity matrix row 26.

## Decision
- A selector on the toolbar rather than a right-click menu: it is reachable by keyboard and touch; right-click menus are not used elsewhere on this page. The run moves as panels, so the target processor may re-split it into runs per its ports.

## Checks
- VERIFIED (Linux): desktop-ui `i18n` 7 and `ledwall_ui` 7 tests; Chromium run against the real core: the 16-panel run 1-P5 moved to Processor 2 (zone S2 dashed, ports 2A-1 and 2A-2 appear in the Data table, planner warns about shared canvas pixels, as with painting). Screenshots: `ledwall-rebuild/slice4g`.
- NOT RUN: Tauri window, Windows, macOS, right-click menu, comparison with the Swift app, workspace clippy.

## Storage & Cleanup Report
- Disk: about 19 GB used of 252 GB before and after; nothing recovered or removed.
- Remaining oversized: `target/debug` about 8 GB (over the 5 GB flag); `cargo clean` skipped, not justified.
