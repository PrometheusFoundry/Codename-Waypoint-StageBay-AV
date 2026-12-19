# Handoff: project backups (revamp stage 13a, spec §13)

- Owner: GIDEON (cloud session)
- Date: 2026-12-19
- Status: PARTIALLY VERIFIED. Store, core, UI render tests, clippy (native, wasm32, Tauri crate) pass. Real Tauri window NOT RUN. Windows NOT RUN.
- Objective: spec §13 persistence. Every change is already saved at once (autosave exists), so 13a adds manual backups; restore and archives come next.

## Verified accomplishments
- `project-store::backups` (new): `ProjectStore::create_backup(label, stamp)` writes a consistent copy with `VACUUM INTO` to `<project>/backups/<label>-<stamp>[-n].cpbak`. Never replaces a file, labels are sanitised (no path escape, no SQL break), the copy is checked read-only before it is accepted (partial file removed on failure).
- `check_backup` opens read-only: CablePath application id, schema not newer than the app, `PRAGMA integrity_check`. `list_backups`/`list_backups_in` list `*.cpbak` sorted by name and report damaged, foreign and truncated files with a French reason.
- `app-core`: `ProjectWorkspace::create_backup(generated_at)` (stamp `YYYYMMDD-HHMMSS`), `list_backups`; `BackupDto` in app-dto; Tauri commands `ws_create_backup` (returns the full list) and `ws_list_backups`. No new capability or plugin.
- UI: Réglages card "Sauvegardes du projet" (`backups_ui.rs`): button, list newest first with size, schema and check result, closed/empty/error states. It says plainly that restore is not available yet.

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: 542 passed, 0 failed (+7: 3 store, 1 core, 3 UI render). Tauri crate unit test passes.
- clippy `-D warnings` (workspace all targets; wasm32 `--features tauri`; Tauri crate all targets with a stub `dist/`) and fmt: clean.
- Real window (create a backup, see it listed), Windows: NOT RUN.

## Decisions
- Backup holds the database only. Linked originals stay where they were registered. CORRECTION (13b handoff): originals imported with the Copy policy live in `<project>/sources/originals/` and are NOT in the backup; restore (13b) carries them over. Exports are regenerable.
- The app never deletes a backup. Retention is the operator's.

## Known issues
- No restore. Safe design for 13b: restore into a NEW project folder (never overwrite the open one), after the same read-only check.
- No automatic backup before risky actions (pull sheet update, library apply). Candidate for 13b.
- Crash recovery: SQLite transactions already protect each save; no extra journal was added.

## Next step
13b: "Restaurer comme nouveau projet" from a checked backup, optional automatic backup before applying a pull sheet or library update; then archive (zip of project folder with originals) and §14 DXF annotation export.
