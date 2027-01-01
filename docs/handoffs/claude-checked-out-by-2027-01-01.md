# Handoff: checked out by (S5)

Owner: Claude (thread worker). Date: 2027-01-01. Status: PARTIALLY VERIFIED.

## Scope
Advisory "checked out by" notes for records, for people who work on separate copies of a project and exchange department/change packages (ADR-0010). Nothing is blocked: `base_revision` conflict detection at package import stays the only authority.

- `check_out(record, person, note)`: refused if someone else holds it (error names the holder); the holder asking again succeeds.
- `check_in(record, person)`: only the holder.
- `take_over(record, person, reason)`: needs a reason, logged; the previous holder stays in the log.
- `checkout_of`, `list_checkouts`. Checkouts also appear in the activity timeline (kind `checkout`).

## Files changed
- `crates/project-store/src/checkouts.rs` (new), `lib.rs` (migration 50, append-only `sf_checkout_log`), `activity.rs` (one more union branch)
- `crates/project-store/tests/checkouts.rs` (new); `changes.rs` and `cuelist.rs` upgrade tests also drop the new table.

## Checks
- project-store: every test binary run with `--no-fail-fast`, 0 failures (new checkouts test: 2 passed).
- NOT RUN: app-core wrapper (permission check), Tauri, UI, clippy, any real multi-machine exchange.

## Known issues / remaining
- No app-layer wrapper or screen. The navigation thread owns screens for package, activity and compare/revert; a checkout badge belongs with them.
- Migration number 50 is taken at merge time; another open PR that also adds a migration will need a renumber.
- Real simultaneous editing on a shared network folder is NOT RUN and not claimed.

## Next step
App-layer wrapper plus badge on the record screens (with the navigation thread).

## Storage & Cleanup Report
Measurements NOT RUN (cloud session). Build artifacts removed: none. Remaining oversized directories: UNVERIFIED. Skipped: all cleanup (policy forbids wholesale `target` deletion). Recommended: measure `target` on the next local session.
