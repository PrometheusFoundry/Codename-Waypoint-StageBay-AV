# LED wall: Split Wall presets

- Owner: LED wall rebuild thread
- Date: 2026-12-26
- Scope: ledwalltool's Split Wall menu (MIT, Copyright (c) 2026 Sam Anderson), in the wall inspector under Cabling.

## Files changed
- `crates/ledwall/src/split_edit.rs` (new, pure): `split_wall(project, wall, n, axis)`. Even split into 2 to 4 sections by columns or 2 to 3 by rows; section 1 (left, or top) stays on the wall's processor, the others go to the project's other processors in order; `n = 1` hands everything back. Errors: wrong count, wall too small, not enough processors (says how many to add).
- `crates/ledwall/src/canvas.rs`: `place_wall` now places a wall on every processor that drives it (was the main one only); the split puts new sections in free canvas space.
- `apps/desktop-ui/src/ledwall_ui.rs`, `apps/desktop-ui/src/i18n_en.rs`, parity matrix row 26.

## Decisions
- "Inside One Canvas" pieces (several sections on one processor) are not built: they need the planner to treat several zones of the same processor as separate feeds, which I did not verify. PLANNED.
- The comp template as PNG is not built: it needs an SVG renderer dependency (resvg). Decided to keep the SVG template only for now.

## Checks
- VERIFIED (Linux): ledwall crate tests all pass (split_edit 2, attach_edit, canvas, models_fit); desktop-ui `i18n` 7 and `ledwall_ui` 7; Chromium run against the real core: IMAG Left split 2 left/right, then 2 top/bottom (rows 5 to 7 on Processor 1, rows 1 to 4 on Processor 2, dashed zone, no canvas warnings), then back to main. Screenshots: `ledwall-rebuild/slice4j`.
- NOT RUN: Tauri window, Windows, macOS, 3 and 4 sections in the browser, Swift app comparison, workspace clippy.

## Storage & Cleanup Report
- Disk: about 19 GB used of 252 GB before and after; nothing recovered or removed.
- Remaining oversized: `target/debug` about 8 GB (over the 5 GB flag); `cargo clean` skipped, not justified.
