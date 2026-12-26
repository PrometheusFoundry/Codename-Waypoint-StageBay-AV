# ADR-0017: Ceiling height on a 2D plan

- Status: rule chosen by Mubeen on a decision card, 2026-12-26 ("Twice per
  cable, one height"). Implementation PROPOSED (draft PR).
- Date: 2026-12-26.

## Context
The drawing is flat, so a cable that goes up to a ceiling, truss or tray and
down to its device is longer than its plan path. Nothing may be invented: the
height must be a stated, approved project value, shown as its own line in the
length breakdown.

## Decision
1. One project ceiling height (integer µm, 0 < h <= 100 m) with an approver
   and a date, like slack. Migration 45: table `ceiling_height` (zero rows
   until set) and append-only `ceiling_height_history` (removals included).
2. Every cable calculated from a trace adds **2 x h** (up at one end, down at
   the other) as one `RuleKind::VerticalTransition` rule `RISE-CEILING` with
   the saved revision. The engine already excludes an unapproved rule with a
   warning, so a height without approver and date changes no length.
3. Cables that only follow another cable's path (`same_path` in ADR-0015) get
   the same rise. A pull-sheet length is the cable itself and gets nothing.
4. The measured path is never changed; slack is computed on it as before.
5. Per-department heights and a per-cable rise are not built; this rule can
   grow to them without changing the saved data.

## Consequences
Existing projects keep their lengths (no row, no rise). Changing the height
changes every traced length and the cable needs totals the next time they are
computed.
