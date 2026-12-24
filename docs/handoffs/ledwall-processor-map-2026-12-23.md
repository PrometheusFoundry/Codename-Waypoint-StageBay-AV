# Handoff: LED wall rebuild from ledwalltool, slice 3 (Processor Map), 2026-12-23

- Owner: Claude (Sonnet 5.5). No named subagents invoked. Skills: none invoked.
- Scope: ledwalltool's Processor Map (MIT, samandrsn/ledwalltool v1.3.1) as the "Carte processeur" centre view. Swift app NOT RUN.

## Changes
- `crates/ledwall/src/canvas.rs` (new, pure): `Wall::set_canvas(feed, x, y)` (main feed or a zone, never negative), `snap` to the panel grid, `auto_pack` / `apply_auto_pack` (biggest window first, lowest then leftmost spot at x = 0 or a placed window's right edge, same rule as upstream), `canvas_map_svg` (every panel in the wall colour with `column.row` numbers, window titles, a transparent draggable `slot` rectangle per window) and `mosaic_svg` (media server mosaic desktop, one block per output with the processors it feeds).
- `ledwall_ui.rs`: processor picker, snap checkbox, Auto-placement button, zoom, drag of a window (outline follows the pointer, saved on release, selects the wall), mosaic strip under the canvas. `ledwall.css` additions.

## Checks
- VERIFIED (Linux): 4 new unit tests (snap, set_canvas on main feed and zone, auto-pack without overlap, canvas and mosaic svg escaping), desktop-ui `i18n` and `ledwall_ui` tests. In Chromium against the real core: drag a window (the planner then reports the window outside the canvas as an error), Auto-placement clears it.
- NOT RUN: touch input, Tauri window, Windows, macOS, the Swift app, "Export PNG" (the page keeps its existing SVG pixel map export), workspace clippy.

## Known limits
- Dragging does not scroll the canvas; the preview moves the outline, not the panels, until release.
- The old `pixel_map::canvas_svg` is no longer used by the page; left in place for callers.

## Next step
Slice 4: Comp & Mask images, Add menu, status bar, hand-wiring and panel painting.

## Storage & Cleanup Report
- Disk before session: 9.0 GB used. After: about 14 GB used (`target/` about 4 to 5 GB, no directory over 5 GB).
- Build artifacts removed: none. Skipped: `cargo clean` (not justified). Recommended: delete `target/wasm32-unknown-unknown` if the allowance fills.
