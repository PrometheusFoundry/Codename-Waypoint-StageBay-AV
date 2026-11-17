# Handoff: Canvas model restyle (GIDEON, cloud)

- **Owner:** GIDEON (cloud) · **Date:** 2026-11-17
- **Branch:** `feat/canvas-style`, based on `feat/ui-polish-fr` (PR #12)
- **Scope:** Mubeen asked the app to follow the Canvas model of the sheet's
  "CablePath AV Waypoint Project Dashboard" tab (HTML/CSS they supplied).

## Changes
- `style.css` rewritten to the Canvas tokens: `#f8fafc` background, white 12px cards
  with `#e2e8f0` border and soft shadow, primary `#2563eb`, success `#16a34a`,
  warning `#d97706`, danger `#dc2626`, neutral `#94a3b8`, system font stack.
- `KpiRibbon`: Câbles, Résolus, Non résolus (excluded from total), Total requis
  (résolus), Stock requis. All from the core summary.
- `StatusDonut`: resolved vs unresolved cable counts (SVG stroke-dasharray, count
  ratio for drawing only; no length arithmetic).
- Footer bar (Canvas controls): Unités pill (real), Zoom and Coordonnées pills show
  "—" with a tooltip, because the CAD plan and geometry are not built.
- The takeoff totals moved from the drawer bar to the ribbon (same test ids).

## Not taken from the Canvas
The milestone KPIs, 10.9 % progress, phase bars and status donut of milestones are
project-management data, not takeoff data. They stay in the sheet/dashboard, not in
the installed app.

## Checks
| Check | Result |
|---|---|
| `cargo test -p cablepath-desktop-ui --features demo` | VERIFIED, 44 pass (2 new) |
| workspace tests, clippy `-D warnings` (demo, tauri wasm32), fmt | VERIFIED |
| Browser demo (wasm-bindgen + Chromium) | VERIFIED, no console errors |
| Tauri window on Windows | NOT RUN |
