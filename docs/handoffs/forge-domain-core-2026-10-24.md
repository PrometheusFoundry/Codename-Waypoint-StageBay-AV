# FORGE handoff: domain core

## Task ID
DT-007

## Status
VERIFIED for tests, fmt and clippy (commands below). One contract deviation, see Outstanding work.

## Objective
Implement `length_from_units` and `calculate` in `crates/domain/src/lib.rs` so all tests in `crates/domain/tests/golden.rs` pass.

## Verified accomplishments
- `length_from_units`: NotFinite, then Negative (`value < 0.0`; -0.0 is zero), then one f64 multiply and one `f64::round`, then OutOfRange if result >= 2^63.
- `calculate`: integer-micrometre sums with `checked_add`; overflow gives ARITHMETIC_OVERFLOW and required_length None, stock Unresolved. Contributions are segments then approved rules; pending rules give RULE_NOT_APPROVED (Warning). Stock is the smallest catalog length >= required (unsorted safe); missing/empty catalog gives STOCK_CATALOG_MISSING, above max gives STOCK_EXCEEDS_MAX.
- 3 unit tests added in lib.rs (upper bound, half-away rounding, overflow in rule stage).

## Files changed
- crates/domain/src/lib.rs
- docs/handoffs/forge-domain-core-2026-10-24.md (this file)
- crates/domain/tests/golden.rs: UNINTENDED whitespace-only reformat, see Outstanding work.

## Verification
- `cargo test --offline --workspace`: `test result: ok. 3 passed` (lib), `test result: ok. 19 passed` (golden), `test result: ok. 0 passed` (doc-tests). 0 failed.
- `cargo fmt --all -- --check`: clean.
- `cargo clippy --offline --workspace --all-targets -- -D warnings`: clean.

## Decisions
- Duplicate segment/rule ids null measured_path, required_length and stock (ambiguous input, possible double count). Reported on the second and later occurrences, subject = id.
- Finding order: route, segments (per segment: duplicate, unresolved, negative, zero), rules, overflow, stock.
- Negative length on a pending rule is not flagged NEGATIVE_LENGTH (rule is excluded; only RULE_NOT_APPROVED). Negative approved rules are still listed in contributions as evidence while the total is nulled.
- If segments sum fine but adding rules overflows, measured_path stays Some and required_length is None.
- Findings subjects: ROUTE_EMPTY, STOCK_CATALOG_MISSING and ARITHMETIC_OVERFLOW use the route id; STOCK_EXCEEDS_MAX uses the catalog revision.
- Duplicate detection uses BTreeSet (no HashMap).

## Model/agent usage
FORGE, running as claude-sonnet-5-5 (Sonnet 5.5), delegated by GIDEON. No other agents used.

## Outstanding work
- DEVIATION: I ran `cargo fmt --all` as instructed, and it reformatted `crates/domain/tests/golden.rs` (line wrapping only; no semantic change, all 19 tests unchanged). No git or backup exists to restore the original bytes. GIDEON should restore the original formatting if it matters, or accept it (note the repo's rustfmt then fails on the original layout, so the formatted layout is what `fmt --check` requires).
- Fixture EXPECTED.md arc value was not independently checked beyond the golden test.

## Next actions
GIDEON: review the golden.rs formatting question, run critic review of lib.rs, then proceed to next milestone task.
