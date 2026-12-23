# Handoff: LED wall rebuild from ledwalltool, slice 1 (2D Map), 2026-12-23

- Owner: Claude (Sonnet 5.5). No named subagents invoked. Skills: none invoked.
- Scope: first slice of rebuilding the Video & LED page screen by screen after ledwalltool (samandrsn/ledwalltool v1.3.1, MIT, read from a read-only clone; notice in `docs/third-party`).
- Upstream layout used as the target: sidebar (walls, processors), centre views 2D Map / 3D / Processor Map / Comp & Mask / Resources, inspector on the right, status line at the bottom.

## Changes
- `crates/ledwall/src/map_svg.rs` (new, pure): the 2D map of one wall as SVG. Layers Data, Power, Processors, Structure. Data and Power draw each run (power: each fer leg) as a coloured path with panel numbers, an arrow on the last panel, a label pill on the first, phase and Socapex under power labels, a backfeed tag. Processors colours panels by processor and outlines split zones with a pill per zone. Structure labels panels `column.row`, tags rigging attach points with letters (top row when flown, bottom when ground stacked) and shows hinge angles. Column numbers on top, `R1..` on the right. Unwired panels in Data/Power show a red `!`.
- `apps/desktop-ui/src/ledwall_ui.rs`: the centre view "Carte 2D" has a layer bar, zoom (minus, fit, plus), a hint line, one pill per run under the drawing (click to highlight a run), click on a panel picks its run (Data/Power) or cuts it out/back (Structure). Centre tab names follow upstream: Carte 2D, 3D, Comp et masque, Carte processeur, Etiquettes.
- `apps/desktop-ui/ledwall.css` (new, shared tokens only; `style.css` untouched) and its link in `index.html`; English texts added.

## Checks
- VERIFIED (Linux): `cargo test -p cablepath-ledwall --features import,serde --lib map_svg` (4 tests: every layer draws every wall of the Demo Arena Set, one path per run, names escaped, missing wall), desktop-ui `i18n` and `ledwall_ui` tests.
- VERIFIED in Chromium against the real core (webhost harness): the Demo Arena Set imported, every layer, run selection, every centre view and every bottom table. Screenshots are attached to the thread.
- NOT RUN: a real Tauri window, Windows, macOS, comparison with the Swift app, clippy/fmt on the whole workspace, the full desktop-ui suite.

## Known limits
- Hand-wiring (Custom mode), painting panels to another processor, dragging a run, and the distro strip above the wall are not built yet. The Resources view, the Processor Map's drag and snap, Comp & Mask images and the Add menu are next slices.

## Exact next step
Slice 2: Resources dashboard (bars per processor, port grid) as a centre view; then Processor Map drag and Auto-Pack.

## Storage & Cleanup Report
- Disk before session: 9.0 GB used of 252 GB (60 GB available allowance).
- Disk after session: see end of thread; target/ about 4 GB at the time of writing (under the 5 GB flag).
- Build artifacts removed: none yet. Temporary worktree for the "before" screenshots is outside the repo and is removed after use.
- Remaining oversized directories: none above 5 GB.
- Skipped: no `cargo clean` (not justified).
- Recommended: delete `target/wasm32-unknown-unknown` if the allowance fills.
