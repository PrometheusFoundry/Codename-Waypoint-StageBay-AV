# Waypoint workspace implementation spec (GIDEON, 2026-11-18)

Source: Mubeen's master UI/UX brief (2026-11-18) and the plan doc
https://claude.ai/artifact/A82YjpdBBdcxasCWJR4kq2. This supersedes the light
"Instrument" look of `ui-revamp-2026-11-17.md`; the layout ideas (no page
scroll, docked takeoff, motion rules) carry over.

## Hard rules (unchanged)
- The UI never computes a cable length. Pan, zoom and cursor coordinates are
  display geometry in drawing units only.
- No invented numbers. Anything without a backend is a labelled concept
  (`NotBuilt` or a "Concept · non construit" chip), never sample data.
- French labels. Tauri CSP `style-src 'self'`: no `style=""` attributes;
  data-driven values via CSSOM (`style:prop=`) or SVG attributes.
- Every existing `data-testid` keeps its meaning. Tests may be adapted to new
  markup, never weakened.
- Font: Segoe UI stack (no font download). Tabular figures for numbers.

## Design tokens (dark)
```
--bg-0 #111820  app + canvas      --accent   #008BD1 active tool, existing route, primary button
--bg-1 #18232F  rails, bars, dock --accent-2 #36B9F5 selected route, measurements, focus ring
--bg-2 #202C39  panels, inputs    --text #F1F5F9   --text-2 #A8B5C4
--line #344353  borders, grid     --ok #25C77A  --warn #F2B84B  --err #E45C5C
```
Spacing 4/8/12/16/24 px, radius 4/6 px, 1 px borders, no shadows except
floating menus. Type 11/12/13/14/16/20 px. Motion: panels and dock only
(160–240 ms, custom ease-out), none on tools/selection/keyboard; reduced
motion respected. Visible focus ring (2 px `--accent-2`).

Route colours on the canvas carry state only:
- selected / being drawn: `--accent-2`, 4 px
- existing resolved: `--accent`, 3 px
- unresolved / invalid: `--err`, dashed
- review (amber), verified (green), manually adjusted: NOT drawn yet (no
  backend); listed in the legend as "à venir".
Equipment markers: source/destination of the selected route get distinct
markers (ring = source, filled = destination).

## Shared state
`src/workspace_state.rs` (GIDEON): `Tool {Select, Pan, Route}`,
`Selection {None, Route(id), Object(snap id)}`, `Section`, and the `Workspace`
struct of signals (tool, selection, cursor, zoom, hidden_layers). Use it; do
not add a second selection mechanism.

## Layout (≥ 1280 px, no page scroll)
```
┌ top bar 44: logo · project ▾ · drawing ▾ · ……… · save state · offline ┐
├ rail 52 ┬ tool bar 40 (workspace only) ────────────────┬ context 320 ┤
│ icons   │ canvas (65–75 % of the area)                  │ panel       │
│ 6 nav   │                                               │             │
│         ├ takeoff dock (collapsible, resizable 120–60vh)┴─────────────┤
└─────────┴ status bar 24: x, y · scale · units · zoom % · cables n/n ───┘
```
The left rail navigates sections (`Section`); the Drawings section is the
workspace. The cable list, layers and blocks move into the context panel's
"Plan" view (nothing selected) and the dock.

## Parts
- Workspace canvas (FORGE A): see `forge` contract A.
- Shell, sections, dark restyle (FORGE B): see `forge` contract B.
