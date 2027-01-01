# Handoff: activity timeline (S3)

Owner: Claude (thread worker). Date: 2027-01-01. Status: PARTIALLY VERIFIED.

## Scope
`ProjectStore::activity_timeline(&ActivityFilter)`: one read-only, newest-first list built from rows the app already writes: record revisions, raised changes, acknowledgements, grants and revokes, package conflicts and their resolution, generated documents. Filters: department, actor, kind, limit (default 200, max 2000). No migration, no new table, no copy of data.

## Files changed
- `crates/project-store/src/activity.rs` (new), `lib.rs` (module + exports)
- `crates/project-store/tests/activity.rs` (new)

## Decisions
- Events the app does not record yet (imports, validation decisions, package generation other than documents) are absent; nothing is inferred. Adding them means recording them first.
- Document and conflict-created rows have no actor in their tables, so the actor is empty.

## Checks
- project-store `activity` test: 1 passed (merge of four event kinds, actor, kind and limit filters, newest-first order).
- NOT RUN: full workspace tests, clippy, Tauri command, "Activity" screen, grants/conflicts event kinds in a test, any real window.

## Remaining
App-core pass-through, Tauri command, Activity screen with filters; record imports and validation decisions as events.

## Next step
S4 compare and revert (adds a new revision, shows a version label).

## Storage & Cleanup Report
Measurements NOT RUN (cloud session). Build artifacts removed: none. Remaining oversized directories: UNVERIFIED. Skipped: all cleanup (policy forbids wholesale `target` deletion). Recommended: measure `target` on the next local session.
