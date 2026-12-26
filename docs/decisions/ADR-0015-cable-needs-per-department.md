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

1. **Explicit**: sheet line and trace links; a design link whose cable number is
   a trace id, a sheet id or another link's number. Patches with one number
   between the same two devices are one multicore cable. A number used between
   **other** ends joins a trace, a sheet line or the other view of the design
   (they may name the devices differently) unless the types differ; two patches
   of one view between other devices are two cables. A link whose ends agree takes the number
   first. Both cases raise
   `NUMBER_ENDS_DIFFER`, which says what was counted.
2. **Same two ends and compatible category**, in either direction. Names are
   compared without case, accents or extra spaces, with `-` and `_` read as a
   space; a device matches by id or by name. There is no fuzzy matching
   (`RACK-01` is not `RACK-1`). An unknown category is compatible with any, and
   typed records are matched before untyped ones. One record takes one cable:
   same category first, then same department, then the first id.
3. Anything left is its own cable.

The patch diagram and the signal flow are two views of one design: between two
ends the higher of the two is the design's count. The doubts below compare them
like two sources. A signal word the category table does not know, on a link
without a connector, is no proof of another cable: it joins the cable between
its ends, first one of that name. If no patch on that cable has the same signal,
`TYPE_CONFLICT` says both names. Under other ends it is compared with every
category.

So the count between two ends is the **highest** of the sources (M). The order
in which records are read never changes a count: ties go by id.

Nothing is merged by guess and nothing is dropped in silence. The list says:

| Finding | When |
|---|---|
| `COUNT_MISMATCH` | the sources that have cables between two ends disagree; the three numbers and the count used (M). The sheet's number is the quantity it states |
| `TYPES_DIFFER` | between two ends, sources give other types, so there are more cables than any one source has |
| `POSSIBLE_DOUBLE` | in one category, sources place cables between ends that have nothing in common (design, sheet, traces, LED wall). Patches inside a rack are left out. Untyped cables are compared with every category |
| `NUMBER_ENDS_DIFFER` | see step 1 |
| `AMBIGUOUS_NAME` | several devices of one view have the same name. Their cables never borrow a path through it |
| `TYPE_CONFLICT` | one cable by its number, multicore or ends, two types, or a type and an unknown signal word. The operator's type is used |
| `QUANTITY_UNREADABLE` | not a whole number, or above 1000: counted as one |
| `QUANTITY_ZERO` | the sheet states 0: no cable, unless the line has routes; the number kept is given |
| `TRACE_NOT_MEASURED` | a saved route that has no measure now: its ends are unknown, so nothing can match it |
| `SHEET_LENGTH_UNREADABLE` | see section 3 |

A blank quantity is one cable, or as many as the line has routes. LED wall
cables are listed as they are and never matched.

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
gives no length and raises `SHEET_LENGTH_UNREADABLE`; so does `1,000`, which can
be one or a thousand. The cell is read as the length of **one** cable, whatever
the quantity. No missing length is filled in. The takeoff, its exports and the
pull list are unchanged: a sheet length still never enters them.

Stock pieces come from the engine (`JoinFewest`, ADR-0003) and only when the
cable's type has standard lengths in the library or the inventory. The category
alone never picks a type (SDI and SDI 12G are both "SDI / BNC"). LED wall
pieces are the planner's own choice, when it is a length the planner stocks.

### 4. Category

The physical cable: SDI / BNC, HDMI, DVI, DisplayPort, Fibre, Network, Audio
XLR, Speaker, DMX, USB, Socapex, Power. It is read from the type name (trace,
then sheet), else from the diagram's connector and signal. A name the table does
not know takes the connector the library or the inventory gives that type, else
it is its own category under that name (`P4`, `337`), never forced into another;
case, accents and dashes do not make two names.
XLR with 4 pins or more is DMX only when the name or the signal says so. No
information at all is "unknown". Categories hold the cable types, and types hold
the stock lengths.

### 5. Department

First that applies:

1. the trace's department (the operator's choice);
2. the sheet line's `system` cell, when it names a department;
3. a power or Socapex cable of the diagram: Electrical;
4. both devices of the link in the same department;
5. the signal (SDI and sync: Video, balanced audio: Audio...);
6. the category's usual department (DMX: Lighting; network, fibre and USB have
   none);
7. none: listed under "no department", never dropped.

Departments are the project's `cable_departments` rows (ADR-0012), by key, so a
custom one works without a code change. LED wall data is Video and its power is
Electrical.

### 6. Interface

- `ProjectWorkspace::cable_needs()` returns `CableNeedsDto` (departments,
  categories, types, stock lines, the cables, findings). Totals come from the
  core; the UI adds nothing up.
- Commands `ws_cable_needs` and `ws_export_cable_needs { kind }`: CSV,
  `summary` (three blocks with a header each: a row per type with the pieces to
  pull, the totals, what to check) or `cables` (a row per cable with its
  evidence). Every drawing is measured first.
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
