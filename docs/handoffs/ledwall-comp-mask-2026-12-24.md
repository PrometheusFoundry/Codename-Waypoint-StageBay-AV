# Handoff: LED wall rebuild from ledwalltool, slice 4a (Comp & Mask), 2026-12-24

- Owner: Claude (Sonnet 5.5). No named subagents invoked. Skills: none invoked.
- Scope: ledwalltool's Comp & Mask screen (MIT, samandrsn/ledwalltool v1.3.1). The Swift app was NOT RUN.

## Changes
- `crates/ledwall/src/comp_edit.rs` (new, pure): `scene_svg` (every panel in the wall colour, names, sizes, blue comp outline, grey outside area, red outline for walls outside, a draggable `slot` per wall), `mask_pixels` (grey+alpha raster, panels transparent, everything else black), `move_wall` with panel-grid snap (pins the other walls first, as upstream), `freeze_layout`, `arrange_stage`, `arrange_match_input`, `set_visible`, `slices_csv`, `PRESETS`.
- `crates/app-core/src/workspace.rs`: `export_led` kinds `comp-mask` (PNG), `comp-template` (SVG) and `comp-slices` (CSV), written to the project `exports/` folder. New direct dependency `png` (see `docs/third-party/png.md`).
- `apps/desktop-ui/src/ledwall_ui.rs` and `ledwall.css`: toolbar (comp size with one-panel steppers, Size menu with Fit to walls and nine presets, Layout menu, Walls visibility menu, snap, labels, Export menu, outside warning, zoom), drag on the canvas. The existing right panel and Slices tab stay.

## Checks
- VERIFIED (Linux): 4 new crate tests (scene, mask, move and snap, match-input and CSV escaping), the app-core export test (PNG signature, SVG, CSV), desktop-ui `i18n` and `ledwall_ui` tests. Chromium against the real core: drag with snap, Size menu, Fit, Match input layout, hide a wall, outside warning. The mask PNG was produced from the demo set (8448x2112, 40 KB) and checked: panels transparent, rest black.
- NOT RUN: the export buttons in the browser (the web harness has no export command; the core export is covered by the test), the Tauri window, Windows, macOS, the Swift app, touch input, workspace clippy, full desktop-ui suite.

## Known limits and not done
- Template is exported as SVG (upstream: PNG); text rendering to PNG would need a rasterizer.
- Output slices table is still the bottom Slices tab, not under the canvas.
- Dragging does not scroll the canvas.

## Next step
Slice 4b: Add menu, status bar, hand-wiring and panel painting, distro strip.

## Storage & Cleanup Report
- Disk before session: 24% used of 252 GB (17 GB used, 53 GB free by `df`; the session allowance is the limit). After: same, about 17 GB used.
- Storage recovered: none. Build artifacts removed: none.
- Remaining oversized directories: `target/debug` 5.7 GB (over the 5 GB flag; `deps` 5.1 GB). Total `target` 6.5 GB, under the 10 GB flag.
- Skipped: `cargo clean` (not justified; a full rebuild costs more than the space is worth). Recommended: remove stale test binaries in `target/debug/deps` if space runs short.
