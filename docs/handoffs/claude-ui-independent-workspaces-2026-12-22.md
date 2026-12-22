# Independent workspaces (2026-12-22)

- **Owner:** Claude, UI rework
- **Scope:** every workspace opens and saves without a named project.
- **Status:** VERIFIED on Linux in the real window; Windows and macOS NOT RUN.

## What changed

When no named project is open (first start, last project not found, "Fermer le
projet"), StageBay opens a scratch project kept in the app's local data folder
(`scratch/Sans projet.cablepath`). It is a normal project folder, so System
design, Video and LED, Cues, Library and the rest work and save as usual, and the
work is there at the next start. The title bar says "Sans projet".

"Enregistrer comme projet…" (File menu and Project page) copies it to a folder
the operator chooses and opens that copy. The old scratch folder is renamed
"Sans projet (ancien N)", never deleted. A scratch that no longer opens is set
aside the same way and named in the opening notices.

## Files

- `crates/app-core/src/scratch.rs`, `workspace.rs` (`scratch` flag), `crates/app-dto` (`WorkspaceStateDto.scratch`)
- `apps/desktop-tauri/src-tauri/src/lib.rs`: `ws_open_scratch`, `ws_save_scratch_as`
- `apps/desktop-ui/src`: `app.rs`, `project_ui.rs`, `menu_ui.rs`, `shell.rs`, `workspace_state.rs`, `i18n_en.rs`

## Decisions

- The scratch path is never saved as the last project.
- The built-in synthetic sample now shows only if the scratch cannot be opened.
- Old scratch folders are not cleaned up by the app.

## Checks

- `scratch_project` (3 tests), app-core, app-dto and interface suites: pass.
- clippy with warnings denied (workspace; wasm interface) and fmt: clean.
- Real window on Linux with an empty profile: every workspace opened with no
  "open a project" screen; a cable traced without a project was there after a
  restart; saved as "Salle A" with its drawing and cable; closing it returned to
  an empty "Sans projet".
- NOT RUN: Windows, macOS, the system save dialog itself (the command was
  called directly).

## Known limits

- Audio strips are still not saved (open with or without a project).

## Next step

StageBay right-click menu, then the cue and live view.
