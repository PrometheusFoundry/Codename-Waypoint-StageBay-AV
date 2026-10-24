# Handoff: CRITIC review of the domain core (DT-008)

- **Task ID:** DT-008
- **Status:** VERIFIED (review ran; GIDEON reproduced and fixed the accepted findings)
- **Objective:** Independent read-only review of `crates/domain` (`calculate`,
  `length_from_units`) written by FORGE in DT-007.
- **Model/agent usage:** CRITIC role, `claude-sonnet-5-5` (self-reported), run
  as a general-purpose subagent with `model: sonnet` because the project agents
  are not loaded in this cloud session. It wrote no repo files. GIDEON (Opus 5.5)
  recorded this file and applied the fixes. FORGE and CRITIC are the same model
  family, so a different-family review (NVIDIA) is still queued.

## Findings and disposition

| # | Severity | Finding | Disposition |
|---|---|---|---|
| 1 | Major | A route whose segments are all zero length resolved to 0 m and selected stock | Fixed: new Error `ROUTE_NO_LENGTH`, total nulled. Test `all_zero_route_is_unresolved` |
| 2 | Major | Catalog not validated: a 0 m stock length could be selected; negative entries gave a misleading `STOCK_EXCEEDS_MAX` | Fixed: entries <= 0 are ignored and raise Error `STOCK_CATALOG_INVALID`. Test `non_positive_catalog_entries_are_flagged_and_ignored`. Catalog approval state is a model gap, logged as outstanding |
| 3 | Minor | `Approved { by: "", date: "" }` counted as approved | Fixed: blank approver or date is treated as not approved (`RULE_NOT_APPROVED`, excluded). Test `approval_without_approver_or_date_counts_as_pending` |
| 4 | Minor | Silent quantisation above 2^53 um | Fixed: `length_from_units` returns `OutOfRange` above 2^53 um (about 9 000 km). Test `unit_conversion_refuses_values_beyond_exact_f64_range` |
| 5 | Minor | Tiny positive inputs round to 0 without a signal | Accepted as designed (round to nearest um). Now caught downstream by finding 1 when a whole route is zero; per-segment it stays a warning |
| 6 | Minor | Catalog problems are not reported while the route is blocked | Accepted: one blocking problem at a time is acceptable for now; revisit with the validation screen |
| 7 | Minor | `Length::from_mm` used unchecked multiply | Fixed: returns `Option<Length>` via `checked_mul`. Test `from_mm_is_checked` |

## Verification (GIDEON)

- `cargo test --offline --workspace`: lib 3 passed, golden 24 passed, 0 failed.
- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -D warnings` clean.
- Spike: 7 passed (unchanged).
- FORGE's `cargo fmt` reflow of `tests/golden.rs`: checked against the committed
  red version with whitespace and trailing commas normalised: identical tokens.

## Outstanding

- Model catalog approval state (approved by/date, like rules).
- Different-family review by NVIDIA strong on the PC (no client data).
