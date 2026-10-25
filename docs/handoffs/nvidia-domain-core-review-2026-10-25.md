# NVIDIA review: domain core (DT-009)

- Date: 2026-10-25
- Requested model: nvidia/nemotron-3.5-super-vl-120b-a12b
- Served model (API `model` field): private/nvidia/nemotron-3.5-super-120b-a12b
- Tokens: prompt 10422, completion 2056, total 12478 (reasoning 0; thinking disabled)
- Adapter: ~/.claude/bin/nv.mjs, NV_MAX_TOKENS=6000
- Inputs: crates/domain/src/lib.rs, crates/domain/tests/golden.rs at 6680e61
- Status: advisory. Model output is a proposal, not verified fact.

## Verification note (added by GIDEON, not part of the model output)

Checked against source at 6680e61:
- BLOCKER #1 (`is_resolved` ignores stock): not a live bug. The model concedes that every unresolved-stock path currently pushes an Error. It is a valid hardening point: `is_resolved` could also require `StockSelection::Selected`. Recommend MINOR or hardening.
- MAJOR #2 (negative approved rule not blocked): FALSE. lib.rs sets `blocked = true` in that branch (line 355).
- MAJOR #4 (no test for a negative approved rule): FALSE. golden.rs `negative_lengths_are_rejected` (line 292) covers it and asserts `required_length == None` and `!is_resolved()`.
- MINOR #5 (invalid catalog not flagged when the route is blocked): confirmed by reading; design choice.
- MINOR #6 (UB on `inf as i64`): the premise is wrong. Float-to-int `as` casts saturate in Rust, and the guard returns before the cast anyway.
- MINOR #7 (stock edge-case tests): partly covered; not individually verified.

## Model output (verbatim)

## Review: CablePath AV core

### BLOCKER

**1. Wrong length reported as resolved — `is_resolved()` ignores `stock`**
- **Location:** `CalculationResult::is_resolved` (lib.rs)
- **Problem:** `is_resolved()` returns `true` whenever `required_length` is `Some` and there are no error findings, even when `stock == StockSelection::Unresolved`. A route can therefore be reported as "resolved" while no stock length was selected (e.g. missing catalog, catalog exhausted, or all-invalid catalog). Callers treating `is_resolved()` as "ready to order" will report a resolved cable length with no stock.
- **Failing input:** `route = [S1: 10 m]`, `rules = []`, `catalog = None`. `required_length = Some(10 m)`, `stock = Unresolved`, `findings = [STOCK_CATALOG_MISSING (Error)]`. Wait — that has an error, so `is_resolved()` is false. Better: `catalog = Some(empty)`. Same result: error finding present. To get *no* error finding but unresolved stock is impossible in current code because missing/empty catalog always pushes an error. However, the *contract* is still wrong: `is_resolved()` should require `stock` to be `Selected`. As written, if a future change removes the `STOCK_CATALOG_MISSING` error but leaves stock unresolved, `is_resolved()` would wrongly return `true`.
- **Fix:** `is_resolved()` should also match `self.stock == StockSelection::Selected { .. }`.

---

### MAJOR

**2. Negative rule length is not blocked (wrong required length reported as resolved)**
- **Location:** rule-processing loop, after the `approved` check (lib.rs)
- **Problem:** When a rule has a negative `length` and full approval, the code pushes a `NEGATIVE_LENGTH` error but **does not set `blocked = true`** (unlike the segment branch). The negative contribution is still pushed into `contributions` and included in the checked sum. If the sum does not overflow, `required_length` is computed with a negative term and `is_resolved()` returns `true` (no error? there *is* an error finding, so `is_resolved()` is actually false — but `required_length` is still `Some` with a wrong, reduced value, and downstream consumers may use it before checking findings).
- **Failing input:** `route = [S1: 3 m]`, `rules = [NEG: Allowance, -1 m, approved]`. `required_length = Some(2 999 999 999 um)` with a `NEGATIVE_LENGTH` error; a consumer that only checks `required_length.is_some()` gets an underestimated cable length.
- **Fix:** Add `blocked = true;` in the negative rule-length branch (and skip pushing the contribution).

**3. Stock selection ignores invalid catalog entries but still reports `STOCK_EXCEEDS_MAX` when valid entries exist yet none suffice**
- **Location:** stock-selection block (lib.rs)
- **Problem:** `usable` filters out `<= 0` entries, so selection is correct. However, when a catalog contains *some* valid entries but none are `>= required`, the code reports `STOCK_EXCEEDS_MAX`. That is semantically correct, but the message says "required length exceeds the longest catalog stock length" even though the longest *valid* length may be shorter than the longest *invalid* (negative/zero) length. Minor wording issue; not a blocker. The real MAJOR is #2 above.

**4. Missing test: negative approved rule reduces required length without blocking**
- **Location:** `crates/domain/tests/golden.rs` (and lib.rs unit tests)
- **Problem:** No test covers an approved rule with a negative length. The golden suite asserts `negative_lengths_are_rejected` but only checks that `required_length` is `None` — it does not assert `blocked` behavior or that the negative term is excluded. Given the code bug in #2, this test would pass even though the length is wrong.
- **Failing input:** as in #2.

---

### MINOR

**5. `STOCK_CATALOG_INVALID` finding is raised even when catalog is `None`**
- **Location:** stock block, `invalid` computation (lib.rs)
- **Problem:** `input.catalog.is_some_and(|c| ...)` is `false` when `catalog` is `None`, so no invalid finding is raised there — correct. But when `catalog` is `Some` with invalid entries *and* `required_length` is `None` (blocked earlier), the invalid-catalog check is skipped entirely because it sits inside `if let Some(required) = required_length`. A catalog with negative lengths is never flagged if the route already failed. This is acceptable (fail-fast), but inconsistent with "nothing is ever estimated" — invalid stock data should be reported regardless of route state.
- **Failing input:** route with unresolved segment + catalog with a negative length. No `STOCK_CATALOG_INVALID` finding is produced.

**6. `length_from_units` rounding boundary at exactly 2^53 um**
- **Location:** `length_from_units` (lib.rs)
- **Problem:** `MAX_EXACT_UM = 2^53`. At exactly `2^53` um, f64 *can* represent every integer (it's the first power of two where unit-in-the-last-place is 1). Values *above* 2^53 lose precision. The check `um > MAX_EXACT_UM` allows exactly 2^53, which is fine, but the comment says "Above 2^53 um ... Refuse it" while allowing equality. Not incorrect, but the boundary is confusing. More importantly, `value * factor` can overflow f64 to `inf` for huge values (e.g. `1e300` metres → `inf`), which is caught by `um > MAX_EXACT_UM` only after `.round()` — `inf.round()` is `inf`, which as i64 is undefined behavior in Rust (though in practice it saturates or panics in debug). Actually `inf as i64` is UB in Rust. The code is technically UB for inputs that make `value * factor` infinite.
- **Failing input:** `length_from_units(1e300, LinearUnit::Metre)` — currently returns `OutOfRange` because `inf > MAX_EXACT_UM` is true, but the `as i64` cast on `inf` happens before the comparison? No: `let um = (...).round();` then `if um > MAX_EXACT_UM`. `um` is `f64::INFINITY`. The comparison `inf > 9e15` is true, so it returns `Err` before `as i64`. So no UB in practice. But `1e20` metres → `1e26` um, which is `> MAX_EXACT_UM`, returns error. Fine.
- **Verdict:** Correct as written, but fragile. Leave as MINOR note.

**7. Missing tests for stock selection edge cases**
- **Location:** `crates/domain/tests/golden.rs`
- **Problem:** No test for: (a) catalog with all invalid entries and valid required length (should be `STOCK_CATALOG_INVALID`, no `STOCK_EXCEEDS_MAX`), (b) required length exactly 0 with valid catalog, (c) duplicate segment id where one segment is unresolved (blocked set twice), (d) `is_resolved()` with missing catalog.
- **Failing input:** catalog `[-5 m, 0]`, required `10 m` → expects `STOCK_CATALOG_INVALID` error, `stock = Unresolved`, no `STOCK_EXCEEDS_MAX`. (Covered by golden `non_positive_catalog_entries_are_flagged_and_ignored` second case.)

**8. `SegmentStatus::Measured` with negative length still contributes to `contributions`**
- **Location:** segment match arm (lib.rs)
- **Problem:** A negative measured segment sets `blocked = true` and pushes `NEGATIVE_LENGTH`, but the contribution is still pushed. Since `blocked` is true, the sum is not computed, so `required_length` is `None`. No incorrect arithmetic, but the contribution list contains a negative length that will never be summed. Inconsistent with rule handling (which also pushes despite negative). Minor.

---

### Summary

| Severity | Finding |
|----------|---------|
| BLOCKER | `is_resolved()` does not require `stock` to be `Selected` |
| MAJOR | Approved negative rule length does not set `blocked`; wrong `required_length` can be computed |
| MAJOR | No test for approved negative rule reducing required length |
| MINOR | Invalid catalog not flagged when route is already blocked |
| MINOR | `length_from_units` f64→i64 cast is theoretically UB on infinite intermediate (defensively guarded) |
| MINOR | Missing stock-selection edge-case tests |

**Top priority:** Fix `is_resolved()` to include stock state, and add `blocked = true` (plus skip contribution) for negative approved rules.
