# Handoff: restore and automatic backup (revamp stage 13b, spec §13)

- Owner: GIDEON (cloud session)
- Date: 2026-12-19
- Status: PARTIALLY VERIFIED. Store, core and render tests, clippy (native, wasm32, Tauri crate) pass. Real Tauri window NOT RUN in this handoff (see the window-check note if one was added). Windows NOT RUN.
- Objective: spec §13 recovery. Restore a checked backup, and take a backup before the two updates that rewrite most project data.

## Correction to the 13a handoff
`gideon-backups-2026-12-19.md` said originals "stay where they were registered". That is true only for linked originals. A project that imports with the Copy policy keeps read-only copies in `<project>/sources/originals/<id>/`, and a backup (database only) does not contain them. 13b carries them over on restore, and the 13a card text now says so.

## Verified accomplishments
- `project-store::restore_backup(backup, dest)`: checks the backup read-only, refuses an existing `dest` and a missing parent, copies the database into a new project folder, and copies `sources/originals/` from the project the backup sits in (only when the backup is in a `backups/` folder). The new project is opened once (its own migration backup applies). On any failure only what this call created is removed. Returns copied file count and the number of stored copies that are missing or no longer match their SHA-256 (`bad_stored_copies`).
- Restored originals keep their read-only attribute (tested).
- `app-core`: `ProjectWorkspace::restore_backup(file_name, dest)`. The file name must be a plain name of one of this project's listed backups; `dest` must be an absolute local `<name>.cablepath`; never the open project. `RestoreDto { path, copied_files, bad_copies }`.
- Tauri: `ws_restore_backup`. `ws_apply_pullsheet` and `ws_apply_library` now save a backup first and stop with the error if it cannot be saved, so nothing changes without a safe copy.
- UI: "Restaurer…" on each verified backup, destination field, result line (copies reprises, or copies manquantes/modifiées to expect on open). The open project is not switched; the operator opens the new one from Projets.

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: 548 passed, 0 failed (+6 over 13a: 4 store, 1 core, 1 UI).
- clippy `-D warnings` (workspace all targets; wasm32 `--features tauri`; Tauri crate all targets with a stub `dist/`) and fmt: clean.
- Real window and Windows: NOT RUN.

## Known issues
- Each pull sheet or library update adds a backup file. The app never deletes backups, so they accumulate; retention is manual. A cap or "keep last N" needs your decision.
- Restore opens nothing by itself. A one-click "open restored project" needs the shell's project-switch plumbing.
- The Tauri-layer auto-backup is not covered by an automated test (the commands are thin; the backup call is).

## Next step
Run the window check (`scripts/e2e`; trunk and wasm-bindgen are installed in the cloud). Then archive (zip of project with originals), §14 DXF annotation export, §15 virtualised tables.
