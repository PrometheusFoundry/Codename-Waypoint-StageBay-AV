# Handoff: LED wall rebuild from ledwalltool, slice 2 (Resources), 2026-12-23

- Owner: Claude (Sonnet 5.5). No named subagents invoked. Skills: none invoked.
- Scope: the Resources screen of ledwalltool (MIT, samandrsn/ledwalltool v1.3.1) as a centre view of the Video & LED page. Upstream source read from a read-only clone; the Swift app was NOT RUN.

## Changes
- `apps/desktop-ui/src/ledwall_resources.rs` (new): checks, one card per processor (ports, distros, pixel load, input width and height meters, port grid with load per port, hint when over capacity), inputs (outputs and the processors they drive, mosaic desktop), walls table (size, resolution, weight, kW max/typical, amps, circuits, ports, processors) with a total row, site power (amps per service, phase balance when three-phase is on). Every figure comes from the planner report; nothing is computed in the view except amps from watts and volts.
- `ledwall_ui.rs`: new centre tab "Ressources". `ledwall.css`: meters, cards, port grid. English texts added.
- Left out on purpose: upstream's "Circuits needed per voltage" box and "Would fit on" model suggestions (need planner functions not in the crate yet).

## Checks
- VERIFIED (Linux): desktop-ui `i18n` and `ledwall_ui` tests. In Chromium against the real core with the Demo Arena Set: totals row shows 388 panels, 14.30 MP, 2,444.4 kg, 46.56 kW max, 15.52 kW typical, 17 circuits, 27 data runs, equal to upstream's own demo drawing set.
- NOT RUN: Tauri window, Windows, macOS, workspace clippy, full desktop-ui suite.

## Next step
Slice 3: Processor Map drag and Auto-Pack, Comp & Mask images.

## Storage & Cleanup Report
- Disk before session: 9.0 GB used (60 GB available allowance). After: about 14 GB used; `target/` about 4 to 5 GB.
- Build artifacts removed: none. Remaining oversized directories: none above 5 GB. Skipped: `cargo clean` (not justified).
- Recommended: delete `target/wasm32-unknown-unknown` if the allowance fills.
