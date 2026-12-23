# Create Project workflow, 2026-12-22

Owner: Claude (thread worker). Branch: `claude/project-thread-syy957`, based on `origin/main` 9f30435.

## Scope
Finish "New project": native save window, `ws_create`, active-workspace switch, last-project memory, restart.

## Root cause (VERIFIED by tests on unmodified code)
The save window returns the name as typed. `ProjectWorkspace::create` (and `save_scratch_as`) call `check_project_path`, which only accepts a path that ends in `.cablepath`. A name such as `Spectacle` was refused with "chemin de projet refusé". The UI also kept the typed text as the active and remembered path, so any completed name would have shown a wrong path.
Evidence: 5 of 7 new tests in `crates/app-core/tests/create_project.rs` failed on the unmodified core (`InvalidProjectPath`).

What already worked and was kept: `ProjectStore::create` refuses an existing path and a missing parent; `ws_create` only replaces the open workspace after success; the UI saves the last project only after success; cancel does nothing.

## Changes
- `crates/app-core/src/lib.rs`: `complete_new_project_path` adds `.cablepath` when the name does not end in it (any letter case kept; `Show.v2` becomes `Show.v2.cablepath`).
- `crates/app-core/src/workspace.rs`, `scratch.rs`: `create` and `save_scratch_as` use it before the existing check.
- `apps/desktop-ui/src/app.rs`: after New/Open the UI uses `state.project_path` for the path field, the active project and `last-project.txt`.
- `apps/desktop-tauri/src-tauri/src/lib.rs`: the save window has a "Projet StageBay (.cablepath)" filter.
- Tests: `crates/app-core/tests/create_project.rs` (7), one new test in `scratch_project.rs`.

## Checks
See the results block at the end of this file.

## Real Windows app (debug build, Windows 11, real native "Enregistrer sous" window)
- VERIFIED: New project with an empty path field opens the save window. Saving the default name created `Documents\Projet.cablepath`; title, folder and "Active project" updated, 0 cables, empty page.
- VERIFIED: typed `Soirée d'été Théâtre` (spaces, accents, apostrophe, no extension) created `Soirée d'été Théâtre.cablepath` with a `data` folder; project opened without restart; `last-project.txt` held the new path.
- VERIFIED: restart reopened that project (title and empty state).
- VERIFIED: New project with a path already in the field and an existing folder showed "existe déjà" and left the open project unchanged. The Windows save window also navigates into an existing `.cablepath` folder instead of choosing it.
- NOT SEPARATELY PROVEN: in the real window the new filter may have added the extension before the core saw the name. The core completion is proven by the unit tests, not by the window.
- NOT RUN in the real app: cancelling the window (code path returns early; no test), read-only destination, missing parent, drawing/cable persistence after reopen, moved-folder notice.
- Not tested: an automated test of the Tauri command's "failed create keeps the open workspace" rule (it is by construction: the assignment follows `?`).

## Known issues
- With a path left in the project field, "New project" reuses the field and skips the save window. This is existing design; clear the field to get the window.
- The error text for an existing folder is French from the store ("existe déjà").
- `origin/main` 6e13587 did not build the desktop crate (missing `cablepath_showctl`); fixed on main by #233, which this branch includes.
- The user's own checkout `C:\Users\m.ahmed\StageBay` is 30 commits behind with uncommitted edits in `components.rs` and `render.rs`; it was not touched. Work was done in worktree `C:\Users\m.ahmed\StageBay-create-project`.

## Next step
Review the draft PR; then walk cancel, read-only and moved-folder cases in the Windows app.

## Results (Windows 11, rustc 1.100.1)
- `cargo fmt --check`: pass.
- `cargo test -p cablepath-app-core -p cablepath-desktop-tauri`: 250 passed, 0 failed.
- `cargo clippy -p cablepath-app-core --all-targets -- -D warnings`: pass (one existing manifest warning about an unused dependency).
- `cargo clippy` with `cablepath-desktop-tauri` or `--workspace`: FAILED on 3 lints in `crates/showplayer` (`chunks_exact` with constant size), code this change does not touch.
- `cargo test` for `cablepath-desktop-ui` (native) and `--workspace`: NOT RUN to completion; rustc LLVM ran out of memory compiling `cablepath-desktop-ui` on this PC (also at `-j1`). The WASM release build of the UI and the Tauri debug build succeeded.
- No UI-level automated test was added for the action-to-command flow; the UI change (use `project_path` from the state) is covered only by the real-app run above.
