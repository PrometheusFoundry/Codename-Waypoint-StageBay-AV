# Handoff: cable needs per department and category (ADR-0015)

- **Owner:** GIDEON
- **Date:** 2026-12-26
- **Scope:** answer "how much cable do I need, per department and per category"
  from the design, the pull sheet, the traces and the LED wall. The page that
  shows it is another piece of work.

## Files changed

- `crates/needs` (new, pure): `plan.rs` matches the sources into one list of
  cables, `category.rs` says what each is and whose, `totals.rs` adds up.
- `crates/app-core/src/workspace/needs.rs`: reads the project, runs the engine,
  picks stock lengths, exports.
- `crates/app-dto/src/needs.rs`, `i18n_msg.rs`; `crates/export/src/needs_csv.rs`, `texts.rs`.
- Commands `ws_cable_needs` and `ws_export_cable_needs { kind }` in the Tauri
  crate, with their functions in `apps/desktop-ui/src/api.rs`.
- `docs/decisions/ADR-0015-cable-needs-per-department.md`, `docs/model-registry.md`.

## Decisions

By the project owner (2026-12-26):

1. When the sources disagree, the highest count wins, with a warning that shows
   all three numbers.
2. Pull sheet lengths are used for untraced cables, in a separate provisional
   total.

By GIDEON, to confirm: the sheet's length cell is the length of one cable,
whatever the quantity; no spares are added; an untraced cable between two
devices follows the traced path between them.

## Checks

| Check | Result |
|---|---|
| `cablepath-needs`: 69 tests, 21 of them on random inputs | VERIFIED, all pass |
| `app-core`, `app-dto`, `export`: 373 tests | VERIFIED, all pass |
| `desktop-ui`: 429 tests | VERIFIED, all pass |
| `cargo check` of the UI for wasm32 (`--no-default-features --features tauri`) | VERIFIED |
| `cargo check` of the Tauri crate on Linux | VERIFIED |
| clippy on `cablepath-needs`, all targets | VERIFIED, clean |
| Independent review, four rounds | nothing critical or high left (`critic-cable-needs-2026-12-26.md`) |
| Workspace clippy | NOT RUN |
| Real window, Windows, macOS, CSV opened in Excel | NOT RUN |
| A real project | NOT RUN: synthetic data only |

## Agents and skills

- Ran: ORACLE (rules against code), FORGE twice (random tests; commands), CRITIC
  (four rounds). See DT-030 to DT-033 in `docs/model-registry.md`.
- FORGE's second task was cut by a usage limit before its handoff. GIDEON read
  its whole diff and ran the checks above.
- Skills: using-superpowers, brainstorming, test-driven-development.

## Known issues

- A cable number shared by two cables between other devices joins them, with
  the warning `NUMBER_ENDS_DIFFER`. If they are two cables the count is one short.
- One device named differently in two sources gives two cables, with the warning
  `POSSIBLE_DOUBLE`. Names are never matched by guess.
- In the summary CSV, the totals block repeats the cables of the first block at
  three levels. Do not add the column up across blocks.

## Remaining work and next step

Check the tab in a real window on a real project, outside git.

## Update after the merges

- The page came in with #344 ("Besoins en câbles" tab of Cable Path). Main
  (#341, #342) is merged in too. Checks on the merged tree: core crates and
  `project-store`, `desktop-ui` (453 tests), wasm32 and Tauri `cargo check`, all pass.
- Fixed after that: the tab kept the list of the previous project when another
  was opened. Test in `apps/desktop-ui/tests/department_prompt.rs`; that file
  and the wasm32 check re-run, the full `desktop-ui` suite not.

## Storage & Cleanup Report

- Disk space before session: 9.1 GB used, 60 GB available.
- Disk space after session: 16 GB used, 54 GB available.
- Storage recovered: about 30 GB of the 42 GB in use at the peak.
- Build artifacts removed: test binaries over 20 MB in `target/debug`, a second
  target directory of 9.2 GB, 710 temporary project folders left by the tests.
- Remaining oversized directories: `target` 5.8 GB (over the 5 GB flag).
- Cleanup actions intentionally skipped: `cargo clean`; the dependency cache is
  worth more than the space.
- Recommended maintenance: the app-core tests leave `cpav-*` folders in the
  temporary directory; they should delete them.
