# Handoff: PR #1 finding M2, cap every sum at 2^53 µm

- **Task:** Q5 / M1.1 sub-item (PR #1 CRITIC finding M2)
- **Owner / date:** GIDEON (cloud project thread, Opus 5.5), 2026-11-17
- **Status:** VERIFIED in the cloud (Linux). Windows run NOT RUN.
- **Decision:** Mubeen chose "Cap every sum, change test" on 2026-11-17.

## Files changed
- `crates/domain/src/lib.rs`: `MAX_EXACT_UM` is now a public `i64` (2^53). Both running sums
  (measured path, required length) fail past it, raising `ARITHMETIC_OVERFLOW` and leaving the
  length `None`. Unit test renamed `overflow_in_rules_keeps_measured_path_under_cap`, now uses 2^53.
- `crates/domain/tests/golden.rs`: 4 new golden tests (exact cap kept, path above cap refused,
  single segment above cap refused, rules above cap keep path only); `overflow_is_reported_not_wrapped`
  also asserts `measured_path == None`.
- `docs/ui/ui-contract.md` rule 2: states the new behaviour.

## Checks
- RED: 3 of the 4 new golden tests failed before the change (the exact-cap test passed, as expected).
- GREEN: `cargo test --workspace --exclude cablepath-desktop-tauri` all pass (domain 3 unit + 30 golden,
  app-core 5, app-dto 6, desktop-ui 23). Fixtures unchanged.
- NOT RUN: Windows test run, fmt/clippy (components not installed in the cloud), Tauri build.

## Known issues
- Stock catalog entries above 2^53 µm are not refused; a selected stock length could still exceed it
  if the catalog holds one. Proposed follow-up: treat them as `STOCK_CATALOG_INVALID`.

## Next step
Merge this into `feat/tauri-shell` (PR #1), then re-verify PR #1 on the PC.
