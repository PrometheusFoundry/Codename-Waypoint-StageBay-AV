# ADR-0015: Cable needs per department and category

- Status: **Accepted** for the two rules marked (M), chosen by Mubeen on
  decision cards, 2026-12-26. The rest is PROPOSED (draft PR, awaiting review).
- Date: 2026-12-26. Rules version: `NEEDS-2026-12-26`.

## Context

The takeoff counts drawn traces and pull sheet lines. The design also says
which cables exist: device links in the patch diagram, the signal flow, the
LED wall schedule. A technical director needs one answer: how many cables, and
how much length, per department and per cable category, before everything is
traced and without counting one cable twice.

## Decision

### 1. One line per physical cable

A pure crate (`crates/needs`) turns the records of every source into one list
of cables. Each cable keeps the sources that prove it.

| Source | Gives | Never gives |
|---|---|---|
| Drawn trace | a cable, its measured path, type, department | |
| Pull sheet line | `quantity` cables, ends, type, sheet length | a measured length |
| Diagram patch, signal flow link | a cable, ends, signal, connector, departments of its devices | a length |
| LED wall schedule | home runs, fibre, trunks, power, with the planner's estimate | a measured length |

### 2. Which records are the same cable

In this order, each step only on what is left:

1. **Explicit**: sheet line and trace links (migration 10); a diagram patch
   whose cable number is a trace id, a sheet id or another patch's number.
   Several patches with one number are one multicore cable.
2. **Same two ends and compatible category**, in either direction. Names are
   compared without case or extra spaces; a device matches by id or by name.
   There is no fuzzy matching. An unknown category is compatible with any.
   One record takes one cable, same department first.
3. Anything left is its own cable.

So the count between two ends is the **highest** of the sources (M). When the
sources that have cables there disagree, `COUNT_MISMATCH` shows the three
numbers. When one category has cables only on the diagram and others only
traced or on the sheet, `POSSIBLE_DOUBLE` says they may be the same cables
under different names; nothing is merged by guess.

A blank quantity is one cable. An unreadable one, or one above 1000, counts as
one and raises `QUANTITY_UNREADABLE`.

### 3. Where each length comes from

| Kind | Length | Total |
|---|---|---|
| `measured` | the cable's own trace: engine result, slack included | measured |
| `same_path` | another trace linked to the same sheet line, or between the same two ends: same category first, then the longest. Slack for this cable's own type | measured, named with the trace used |
| `sheet` | the sheet's length cell, as written, no slack added (M) | **provisional** |
| `estimated` | LED wall planner (route, slack, loops), or its typed length | **provisional** |
| `in_rack` | none: both devices are in the same rack | counted only |
| `none` | none | counted only |

Measured and provisional are never added together (M). A sheet cell without a
unit is read in the project's entry unit. A cell that cannot be read exactly
gives no length and raises `SHEET_LENGTH_UNREADABLE`. No missing length is
filled in. The takeoff, its exports and the pull list are unchanged: a sheet
length still never enters them.

Stock pieces come from the engine (`JoinFewest`, ADR-0003) and only when the
cable's type has standard lengths in the library or the inventory. The category
alone never picks a type (SDI and SDI 12G are both "SDI / BNC"). LED wall
pieces are the planner's own stock rounding.

### 4. Category

The physical cable: SDI / BNC, HDMI, DVI, DisplayPort, Fibre, Network, Audio
XLR, Speaker, DMX, USB, Socapex, Power. It is read from the type name (trace,
then sheet), else from the diagram's connector and signal. A name the table does
not know (`P4`, `337`) is its own category under that name, never forced into
another. No information at all is "unknown". Categories hold the cable types,
and types hold the stock lengths.

### 5. Department

First that applies:

1. the trace's department (the operator's choice);
2. the sheet line's `system` cell, when it names a department;
3. a power cable of the diagram: Electrical;
4. both devices of the link in the same department;
5. the signal (SDI: Video, balanced audio: Audio...);
6. the category's usual department (network, fibre and USB have none);
7. none: listed under "no department", never dropped.

Departments are the project's `cable_departments` rows (ADR-0012), by key, so a
custom one works without a code change. LED wall data is Video and its power is
Electrical.

### 6. Interface

- `ProjectWorkspace::cable_needs()` returns `CableNeedsDto` (departments,
  categories, types, stock lines, the cables, findings). Totals come from the
  core; the UI adds nothing up.
- Commands `ws_cable_needs` and `ws_export_cable_needs { kind }`: CSV,
  `summary` (a row per type, then category, department and project totals, then
  what to check) or `cables` (a row per cable with its evidence).
- Computed on request, not stored, no migration, not part of
  `WorkspaceStateDto` (the LED wall analysis is too heavy for every edit).

## Not covered

Spare cables, LED panel jumpers (count shown in the LED wall parts list),
lengths from device positions on the drawing, cables of lighting fixtures from
the patch, power circuits from device loads.

## Consequences

No new third-party crate and no network. A different rule is a new rules
version. The department interface thread shows this list and does not compute
its own.
