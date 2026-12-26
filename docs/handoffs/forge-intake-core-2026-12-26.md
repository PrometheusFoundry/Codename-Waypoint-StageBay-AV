# FORGE handoff: project intake core (ADR-0016, slice B)

- **Owner:** FORGE (Sonnet), assigned by GIDEON. **Date:** 2026-12-26.
- **Branch:** `claude/project-thread-muazo6`. Not committed, not pushed.
- **Status:** PARTIALLY VERIFIED. Core, store and harness are tested; the Tauri shell passes clippy on Linux. Nothing was run in
  the Tauri window or on Windows, and the page was not run against this core.
- **Skills used:** none invoked. Verification is the commands below.

## Scope and behaviour

- Staging in `<temp>/stagebay-intake-<pid>-<n>/<file id>/<name>` (mode 0700 on Unix), outside the project. Removed on
  remove, discard, a successful apply of that file, and when the workspace closes. A second file with the same name
  is shown as `name (2)`.
- Every changing command carries the staging `session`; a mismatch is refused before anything is touched.
- The tick lives in the core (`ws_intake_tick`). The review and the apply use ticked files only. At most one cable
  sheet is ticked. A tick set by hand survives a new reading of the file.
- Apply: equipment originals are registered first, the other files go through their existing imports, then gear,
  video, projection, audio and the record are saved in one transaction (migration 44, `intake_project`).
- An apply names the staging `revision` it was decided on and is refused on any other.
- A cable sheet is applied only when the project has no planned lines and its columns are resolved; otherwise
  `review` is `replaces` or `columns`, it cannot be ticked, and this is asked again inside apply.
- Screens, projectors and LED walls created by an apply are recorded with their review ids (walls: product key).
  An id already applied shows as present and is never made again, even renamed or deleted. Names are still checked.
- The backup is made inside `intake_apply(choices, at)`, after the checks and before the first write.
- Lots: an existing lot item is never changed (a smaller sheet shows `extra_count`, a larger one gets a result line);
  existing unit items grow by units (refused above 500); a lot is made only for a product with no item above 50.
- Saving the scratch project moves the staged files and the session to the new workspace, only on success.
- A drawing the project already has adds nothing and leaves the open plan open.
- A choice naming something that is not in the ticked files is refused.

## Files

- Added: `crates/app-core/src/intake.rs`, `crates/app-core/src/intake_bounds.rs`, `crates/app-core/tests/intake.rs`, `crates/project-store/src/intake.rs`,
  `crates/project-store/tests/intake_doc.rs`, this file.
- Edited: `crates/app-core/{Cargo.toml,src/lib.rs,src/workspace.rs,src/avoffice_import.rs,src/scratch.rs,
  tests/scratch_project.rs,examples/webhost.rs}`, `crates/app-dto/src/i18n_msg.rs`,
  `crates/project-store/{src/lib.rs,tests/changes.rs,tests/cuelist.rs,tests/showfile.rs,
  tests/showfile_departments.rs}`, `apps/desktop-tauri/src-tauri/src/lib.rs`, `Cargo.lock`.
- `crates/app-dto/src/intake.rs` was changed by GIDEON, not by this slice.
- Outside the first file list: `src/scratch.rs` and `tests/scratch_project.rs`, needed because `save_scratch_as`
  now takes `&mut` to move the staged files.

## Decisions

- New dependencies of `app-core`: `cablepath-intake` (workspace); `base64` 0.22.1 (decodes upload chunks,
  MIT/Apache-2.0); `calamine` 0.39.0, `quick-xml` 0.42.0, `zip` 9.10.0 (walk a workbook before it is read; MIT).
  All offline and already in the lockfile. `rusqlite` is a dev-dependency only (a trigger forces save failures).
- Limits: 5,000 lines and 5,000 equipment items per list, 5,000 new items per apply, a 6,000,000-cell rectangle
  per worksheet, 256 MB unpacked per workbook.
- `.avoffice` import now saves its documents in one transaction (`IntakeDocs` gained `racks` and `ip_plan`).
- A product is placed with the library model's default cards, as the Gear catalogue does. One template per product
  is built and copied (300 units: about 67 ms in a debug build).
- The projector aspect is 16:9; distance stays 0. Lens and image width are filled only when exactly one is in the
  ticked files.
- Tables above 32 MiB are kept as documents and not read; a staged file is at most 512 MiB.
- Commands are refused by the existing "no project open" rule.

## Critic round (each reproduced by a failing test first, then fixed)

Tests are in `crates/app-core/tests/intake.rs`.

| # | Reproduced | Test |
|---|---|---|
| 1 duplicates on re-apply | yes | `a_new_quantity_never_duplicates_screens_projectors_or_walls` |
| 2 failed save drops staging | yes | `a_failed_save_keeps_the_staged_files_and_the_session` |
| 3 revision | new behaviour | `an_apply_decided_on_an_older_list_is_refused` |
| 4 cable sheet review, `adds` | yes (lines were replaced) | `a_cable_sheet_that_would_replace_lines_is_never_applied_by_the_intake` |
| 5 broken drawing kept as source | yes | `a_drawing_that_does_not_parse_is_not_kept_as_a_source` |
| 6 reports | yes (record failure silent) | `a_failed_record_without_equipment_is_in_the_report`, `files_written_before_the_equipment_fails_are_still_recorded`, `an_av_office_file_is_written_whole_or_not_at_all` |
| 7 copies after exit | yes (no code removed them) | `releasing_the_intake_removes_the_copies_and_stale_folders_are_swept` |
| 8 bounds | yes: a 1.2 KB xlsx (A1, XFD6000) took 3.2 GB and was kept as a document. A1 + XFD1048576 was already refused by calamine but also kept silently as a document. 20,000 lines were accepted | `a_tiny_workbook_with_far_cells_is_refused_without_the_memory_it_asks_for`, `a_huge_equipment_list_is_refused_quickly`, unit `a_panic_in_a_reader_refuses_the_file` |
| 9 refused sheets, backup, device names | yes | `a_cable_sheet_the_reader_will_refuse_says_so_when_it_arrives`, `a_failed_backup_stops_the_whole_apply`, `a_windows_device_name_is_never_a_file_name` |

A reader panic could not be provoked with a synthetic file; only the guard itself is tested.

## Checks

| Check | Result |
|---|---|
| `cargo test -p cablepath-project-store` | VERIFIED: 182 passed, 2 ignored |
| `cargo test -p cablepath-app-core` (full) | VERIFIED: all passed, intake 36, lib 10; intake and lib re-run after the last edit |
| `cargo test -p cablepath-app-dto` | VERIFIED: 31 passed |
| `cargo test -p cablepath-desktop-ui --test i18n_msg` | VERIFIED: 2 passed |
| `cargo clippy --no-deps -p cablepath-app-core -p cablepath-project-store --all-targets -D warnings` | VERIFIED (existing manifest warning on `cablepath-view`) |
| `cargo clippy --no-deps -p cablepath-desktop-tauri -D warnings` (Linux) | VERIFIED |
| `cargo build -p cablepath-app-core --example webhost` | VERIFIED; curl smoke not repeated after this round |
| Windows and macOS branches of `process_alive` | NOT RUN (no target in the container) |
| Tauri window, exit cleanup at run time, real client files | NOT RUN |

## Known issues and risks

- A CSV of more than 20,000 lines is detected by `cablepath-intake` as a document and ticked (not edited: not mine).
- `.xls` workbooks are not walked before reading; many sheets could still ask for much memory.
- `.xlsb` uses the same walk as `.xlsx` but has no fixture.
- The existing sheet review (`preview_pullsheet_with`) does not call the workbook size check.
- Files are still parsed under the workspace lock: moving it out needs the command split in two steps.
- The sweep leaves folders of another user or in doubt; a reused process id keeps a folder.
- An LED tile matches the library only when the sheet writes the model as the catalogue does.
- If an original registers and the document transaction then fails, the registered copy stays in the project.

## Remaining work and next step

- The page: `revision` in the apply choices, `review` and `adds`, the `intake` result subject.
- Next step: GIDEON reviews, renumbers migration 44 to 44 at merge, then drives the real page against the core.

## Last review round (FORGE, who now owns the whole intake)

The work before this round was committed by GIDEON (`ca68124`), main merged (`a185263`, migration now 44) and the ADR
renamed `docs/decisions/ADR-0016-project-intake.md`. Where the sections above disagree with this one, this one holds.
This round is not committed.

| # | Reproduced | Fix and test (`crates/app-core/tests/intake.rs`) |
|---|---|---|
| 1 area bound per sheet | yes (100 sheets, `.ods`; also `.xls`, and a zip that names both `.xlsx` and `.ods`) | one bound over all sheets, `.xls` walked, every format a zip could be read as is walked: `many_large_sheets_are_bounded_together`, `a_workbook_is_bounded_whatever_it_says_it_is`. Run under `ulimit -v 3000000` |
| 1 understated zip sizes | **no**: zip 9.10 fails an entry past its declared size (`types.rs` sets the size limit, `crc32.rs` enforces it) | code unchanged; `a_workbook_that_understates_its_size_is_not_read` guards the assumption |
| 2 `.avoffice` cables | yes | `cables` in `adds` and in the count: `av_office_cables_are_announced_and_counted` |
| 3 lens | yes | `a_lens_is_picked_only_when_one_lens_product_is_listed` |
| 4 tick on a problem file | yes | `applies()`; `intake_set` clears the tick, `intake_tick` refuses a problem file: `a_file_that_cannot_be_applied_keeps_no_tick_and_unticks_nothing` |
| 5 counts doubled | yes | `a_product_listed_in_two_files_is_counted_once` |
| 6 silent document | yes | `IntakeFileDto.note`: `a_list_that_could_not_be_read_stays_a_document_that_says_why` |
| 9 | wording only | ADR sentence corrected, code unchanged |
| 10 panic inside apply | **no** synthetic file panics a parser there | `guarded_apply` added anyway; only the guard is unit-tested |
| 11 ADR | - | rewritten to what the code does |

New direct dependency of `app-core`: `cfb` 0.16.0 (walks `.xls`; MIT, offline, already in the lockfile).

### Checks, this round

| Check | Result |
|---|---|
| `cargo test -p cablepath-app-core` | VERIFIED: 321 passed; intake (44) and lib (11) re-run after formatting |
| `cargo test -p cablepath-project-store`, `app-dto`, `intake` | VERIFIED: 182, 31, 34 passed |
| `cargo test -p cablepath-desktop-ui` | VERIFIED: 50 suites, 450 passed |
| clippy on app-core, app-dto, project-store, desktop-ui; `-D warnings` on desktop-tauri | VERIFIED; only older warnings (`mvr.rs`, `gear_catalog.rs`, `media_server_ui.rs`, `show_run.rs`, `cablepath-view`) |
| wasm32 build, webhost build | VERIFIED |
| Page in a browser after this round; Tauri window; Windows; macOS | NOT RUN |

### Open

- `.xlsb` has no fixture. The existing sheet review (`preview_pullsheet_with`) does not call the workbook check.
- Parsing still runs under the workspace lock.

### Storage

- Free: 43 GB at the worst point, 50 GB after. `target/` reached 15 GB (over the 10 GB flag); deleted only the
  cablepath test executables over 20 MB under `target/debug/build/*/out` (148 large ones counted there): 7.9 GB left.
- Removed this slice's `cpav-intake*` test folders and two `stagebay-intake-*` folders left by its own
  memory-limit aborts. One folder of a running process was left.

## Storage & Cleanup Report

- Disk before session: 58 GB free; `target/` 2.4 GB.
- Disk after session: 46 GB free; `target/` 12 GB (shared with the other slices running in the same tree).
- Storage recovered: not measured. Removed this slice's temporary test folders (`cpav-intake-t-*`,
  `cpav-intakedoc-*`, one empty `stagebay-intake-*`) and the empty `apps/desktop-ui/dist` made for the Tauri check.
- Oversized: `target/` is over the 10 GB project flag.
- Skipped on purpose: no `cargo clean` (dependency cache still in use by other work).
- Recommended: once all slices are merged, delete old test executables under `target/debug`.
