# FORGE handoff: project-store persistence edge-case tests

- Owner: FORGE. Date: 2026-12-20. Branch: claude/project-thread-pdhcn5 (no commit/push made).
- Scope: test coverage only for crates/project-store. No file under src/ edited.

## Files changed (new)
- crates/project-store/tests/persistence_edge_cases.rs (29 tests, 2 ignored)
- crates/project-store/tests/originals_archive_edge_cases.rs (16 tests, 1 ignored)
- this handoff

## Checks
- `cargo test -p cablepath-project-store`: VERIFIED, all pass (new: 42 passed, 3 ignored; existing suites unchanged and green).
- `cargo test ... -- --ignored` on the 3 ignored tests: all 3 FAIL as described (confirms the suspected bugs).
- `cargo clippy -p cablepath-project-store --tests`: no warnings after fix. rustfmt applied to the two new files.
- NOT RUN: tauri/desktop-ui builds, other crates' suites, cargo fmt --check on the whole workspace.

## Suspected bugs (tests kept, `#[ignore = "suspected bug: ..."]`)
1. numbering_counters_never_go_down: next_route/run/type_number documented "never goes down" (src/workspace.rs ~162,169,173) but save_workspace (~239-250) only applies `.max(1)`. Saving 10/7/5 then 3/2/1 loads 3/2/1; ids can be reused.
2. a_single_empty_header_cell_is_not_turned_into_no_headers: SheetReadingRecord.headers=[""] is stored as "" and load_sheet_reading (~646) maps "" to [] so it does not round-trip.
3. an_archive_does_not_silently_bless_a_corrupted_stored_original: create_archive (src/archive.rs write_archive/project_files) hashes whatever is in sources/originals and never checks the registered SHA-256; a corrupted stored original is archived with a consistent manifest and verify_archive passes.

## Observations (not tested as bugs)
- No takeoff-revision table exists in this crate yet (lib.rs:771 says M1.5), so "immutable revisions" is covered only through the append-only triggers on source_files and the five history tables.
- cable_type_history uses INSERT OR IGNORE keyed on (type_id, revision): editing a type without bumping revision leaves no audit row. Relies on the caller bumping revision.
- A failed migration leaves a v<N>.bak copy behind (harmless).

## Next step
GIDEON decides on the three suspected bugs; un-ignore each test when fixed.
