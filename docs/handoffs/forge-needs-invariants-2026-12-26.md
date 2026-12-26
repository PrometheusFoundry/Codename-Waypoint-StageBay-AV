# FORGE handoff: counting invariants of the cable needs (ADR-0015)

- **Owner:** FORGE, assigned by GIDEON. **Date:** 2026-12-26.
- **Status:** VERIFIED that the failures below reproduce. The test file is **failing on purpose**: 9 pass, 12 fail.
- Nothing committed or pushed. `crates/needs/src` not edited.

## Scope and files

- Added `crates/needs/tests/invariants.rs` (fixed seeds, 1200 cases per random test, own generator and shrinker, no
  dependency, SYNTHETIC data) and this handoff.
- Inspected: ADR-0015, `crates/needs/src/{lib,plan,category,totals}.rs`, `crates/needs/tests/{plan,totals}.rs`,
  `crates/app-core/src/workspace/needs.rs`, the sheet-import linking in `crates/app-core/src/workspace.rs`,
  `AGENTS.md` (FORGE entry), `docs/governance/skills.md`. `tests/category.rs` was run, not read.
- `apps/desktop-ui/tests/render.rs` shows as modified in the working tree; not touched by this task.

## Commands and results

`CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=/tmp/inv-target`, debug.

- `cargo test -p cablepath-needs --test invariants`: 9 passed, 12 failed, 3.7 to 3.9 s with other builds running.
- `cargo test -p cablepath-needs --test plan --test totals --test category`: 29 passed.
- `cargo clippy -p cablepath-needs --all-targets -- -D warnings`: clean. `rustfmt --check` on the new file: clean.

## Passing

Every trace, diagram label and LED cable carried once; each sheet line accounts for max(quantity, own linked routes);
unreadable quantity findings; unique ids for ordinary records; count = highest source and COUNT_MISMATCH exact (known
categories, no explicit link); path is a measured trace, linked or between the same ends; path is same category then
longest (no explicit link); swapping from/to; roll-up adds up at every level; shuffle of the unambiguous records.

## Failing: contradicts an ADR sentence

1. `unknown_categories_never_add_a_cable`. Between Wall and Wall: traces BNC and HDMI; diagram links one untyped, one
   SDI. Actual 3 cables, expected 2. ADR: "An unknown category is compatible with any" and "the count between two ends
   is the highest of the sources". Cause: the untyped link is matched first and takes the SDI cable.
2. `mismatch_is_raised_when_untyped_records_make_sources_disagree`. One BNC trace; diagram links one SDI and one
   untyped, same ends. Actual: no finding, expected COUNT_MISMATCH (2 diagram, 1 traced). ADR: "When the sources that
   have cables there disagree, `COUNT_MISMATCH` shows the three numbers."
3. `the_path_among_linked_routes_is_the_longest`. One line, quantity 3, linked C-001 (10) and C-002 (90). Actual: third
   cable follows C-001, expected C-002. ADR: "same category first, then the longest". `path_of` returns the first linked
   measured route without comparing category or length.

## Failing: duplicate cable ids (the ADR does not state uniqueness)

4. `cable_ids_are_unique_when_a_number_looks_like_a_label`. Two patches, the first unnumbered (label P1), the second
   numbered "P1": two cables with id `P1`.
5. `cable_ids_are_unique_when_an_unlinked_line_has_a_route_id`. Trace C-001 and sheet line C-001, not linked: two cables
   with id `C-001`. Import links equal ids, so this needs the link removed afterwards (reachability in the UI
   UNVERIFIED).

## Failing: result depends on input order (ADR silent on the tie; needs a rule)

6. `shuffling_with_untyped_records_changes_nothing`: HDMI trace, one untyped and one HDMI link: category totals change
   (same cause as 1).
7. `shuffling_with_two_types_in_a_category_changes_nothing`: SDI trace, sheet lines BNC and SDI: types become BNC + SDI
   or SDI x2. A same-type preference would fix it.
8. `shuffling_with_record_departments_changes_nothing`: one sheet line (video), two traces (one audio, one none): the
   department counts change with which trace takes the line.
9. `shuffling_traces_keeps_the_measured_length_in_its_department`: one measured and one unmeasured trace, one link
   between audio devices: the measured cable lands in audio or video.
10. `shuffling_with_sheet_lengths_changes_nothing`: two sheet lines, one rack link: which line gets the rack changes
    "in rack" against "no length".
11. `shuffling_with_explicit_links_changes_nothing`: one unmatched number "S1" on two links between different devices,
    one pair racked: same effect. Likely a data-entry error case.
12. `shuffling_a_mixed_multicore_changes_nothing`: two patches numbered N1, HDMI and Ethernet: the cable is HDMI or
    Network, with no finding. ADR: "Several patches with one number are one multicore cable."

## Open risks (read from the code, not tested)

- A diagram patch and a signal flow link for the same connection are two "diagram" records, so two cables.
- A sheet quantity of "0" with no linked route gives no cable and no finding.

## Skills used

None invoked. Test-first and minimal-fixture debugging followed as described in `docs/governance/skills.md`.

## Next step

GIDEON decides the fixes. Suggested: match known-category records before unknown ones (1, 6), count untyped records in
the mismatch (2), rank linked routes by category then length (3), then a documented tie-break for 7 to 12.

## Storage & Cleanup Report

- Disk space before session: 13 GB used, 57 GB free.
- Disk space after session: 35 GB used, 35 GB free.
- Storage recovered: 75 MB (`/tmp/inv-target`).
- Build artifacts removed: `/tmp/inv-target`, `/tmp/inv.log`.
- Remaining oversized directories: repo `target/` 19 GB (was 2.9 GB) and `/tmp/forge-target` 6.8 GB. Over the 5 GB and
  10 GB thresholds. Neither was built by this task.
- Cleanup intentionally skipped: both directories above, apparently in use by concurrent work.
- Recommended maintenance: once other builds finish, their owners should clear those two.
