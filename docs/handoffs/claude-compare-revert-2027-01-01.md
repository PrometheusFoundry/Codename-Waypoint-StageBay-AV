# Handoff: compare and revert (S4)

Owner: Claude (thread worker). Date: 2027-01-01. Status: PARTIALLY VERIFIED.

## Scope
Store level, one record at a time:
- `diff_revisions(id, a, b)`: fields that differ, with both JSON values.
- `preview_revert(id, to_revision)`: the fields that would change, the departments that may be affected (same rules as a normal change) and the label "Version 4, restored from version 1". Writes nothing.
- `revert_record(id, to_revision, actor, note)`: appends a NEW revision with the older payload and the note "restored from version N". No revision is edited or removed.

## Files changed
- `crates/project-store/src/revisions.rs` (new), `deps.rs` (impact computation split into `impact_from`, same behaviour), `lib.rs`
- `crates/showfile/src/deps.rs` (`field_json`)
- `crates/project-store/tests/revisions.rs` (new)
- Four existing upgrade tests (`changes`, `cuelist`, `showfile`, `showfile_departments`) now also drop `doc_stamp` when they simulate an older schema. They failed after migration 49 (PR 387) without it.

## Decisions
- Ownership and source reference stay as they are now; a revert restores the payload only.
- A deletion revision is not a state to restore; a deleted record can be brought back to a live revision.
- The reserved `show.*` records cannot be reverted here.
- Permission checks are app-layer (`ProjectWorkspace`), like `put_record`. The app-layer wrapper that checks write rights is NOT built yet; do not expose `revert_record` to a screen without it.

## Checks
- project-store and showfile: all test binaries run with `--no-fail-fast`, 0 failures (new revisions test: 2 passed).
- NOT RUN: app-core and workspace tests, clippy, Tauri/UI, real window.

## Remaining
App-core wrapper with permission check, Tauri commands, compare and revert screen, takeoff revisions (separate history, not covered).

## Next step
S5 file-based multi-operator surfacing and "checked out by" note.

## Storage & Cleanup Report
Measurements NOT RUN (cloud session). Build artifacts removed: none. Remaining oversized directories: UNVERIFIED. Skipped: all cleanup (policy forbids wholesale `target` deletion). Recommended: measure `target` on the next local session.
