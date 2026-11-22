# ADR-0003: Percentage slack per cable type, and joining cables on long runs

- Status: **Accepted** (both choices made by Mubeen; this ADR records the rules).
  Slack as a percentage with a min/max per cable type: decision card, 2026-11-18.
  "Join the fewest cables" for runs longer than the longest stock cable:
  decision recorded by the project coordinator, 2026-11-19/20.
- Date: 2026-11-20
- Deciders: Mubeen (product owner); GIDEON (rule text and tests)

## Context

Until now the engine only knew fixed-length rules (`RoutingRule`) and picked
the smallest stock length at least as long as the required length. A run
longer than the longest stock cable was unresolved (`STOCK_EXCEEDS_MAX`), and
traced routes on a drawing got no slack at all. Technicians size slack as a
share of the run, with a floor for short runs and a ceiling for long ones,
and on long runs they couple stock cables.

## Decision

### Slack (`SlackPolicy`)

- `slack = ceil(measured_path × percent_bp / 10 000)` in integer micrometres
  (rounded **up**, never down), then held between `min` and `max`.
- Applied to the **measured path only** (segments), after any fixed rules, as
  one contribution of kind `Slack` with the policy id and revision. Its label
  says the rate and whether it was raised to the minimum or capped at the
  maximum.
- One policy per cable family, plus one default (`family = None`). A route
  uses its family's policy, else the default, else none.
- Like every rule, a policy without an approver **and** a date is excluded
  with a `RULE_NOT_APPROVED` warning. A policy with a rate above 100 %, a
  negative bound, or `min > max` is `SLACK_POLICY_INVALID` (error, no length).
- Never applied when the route is unresolved (no measured path).

### Joins (`SelectionPolicy::JoinFewest`)

1. If one stock length is long enough, pick the smallest such length (same as
   `SmallestAtLeastRequired`).
2. Otherwise use the **fewest** cables `n = ceil(required / longest)`; among
   `n`-cable combinations pick the **smallest total** ≥ required; on a tie,
   the combination with the longer leading pieces (pieces listed longest
   first).
3. `n` is capped at `MAX_JOIN_PIECES = 8`. Above it: `STOCK_EXCEEDS_MAX`,
   unresolved.
4. A join raises a `STOCK_JOINED` **warning** (subject = route id) naming the
   pieces and the number of couplers. It does not block approval; the
   reviewer sees it.
5. No length is added for couplers. If TKNL wants a per-join allowance, that
   is a new approved rule, not a silent constant.

`summarize` counts every joined piece in the stock pick list; the route margin
is `sum(pieces) − required`.

Traced drawing routes use `JoinFewest`. The older synthetic/project-store
routes keep `SmallestAtLeastRequired` until they are migrated to the same
flow.

## Consequences

- `CalculationInput` gains `slack: Option<&SlackPolicy>`;
  `StockSelection` gains `Joined { lengths, catalog_revision }`; the DTO
  mirrors it (`StockSelectionDto::Joined { lengths_um, .. }`).
- Golden tests: `crates/domain/tests/slack_join.rs` (16 tests).
- Open: the exact default policy values are TKNL's to set and approve in the
  app; none is shipped approved.
