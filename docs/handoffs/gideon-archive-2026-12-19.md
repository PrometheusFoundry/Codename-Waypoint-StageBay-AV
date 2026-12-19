# Handoff: project archive (revamp stage 13c, spec §13)

- Owner: GIDEON (cloud session)
- Date: 2026-12-19
- Status: Real Tauri window VERIFIED on Linux with synthetic data. Tests, clippy (native, wasm32, Tauri crate) pass. Windows and macOS NOT RUN.
- Objective: one checked file that holds a whole project, for handover or safekeeping.

## Verified accomplishments
- `project-store::archive`: `ProjectStore::create_archive(dest, name, stamp)` and `verify_archive(path)`. Contents: database copy, `sources/originals/**`, `exports/**`, `MANIFEST.txt` with SHA-256 per file. Written as `.part`, read back, then linked into place; existing files are never replaced; temporary files are removed on every path.
- `verify_archive` refuses: a changed file, a missing file, a file not in the manifest, no manifest, a different manifest format, not a zip, a database that fails the backup check.
- `app-core::create_archive`, `ArchiveDto`, Tauri `ws_create_archive`; Réglages row (destination field, "Archiver le projet", result line).
- ADR-0007 records the format and the `zip` 7.4.0 dependency (same pinned version already in the lockfile).

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: 553 passed, 0 failed (+11 over 13b: 3 store archive, 1 core, 1 UI render, plus restore tests counted earlier).
- clippy `-D warnings` (workspace all targets; wasm32 `--features tauri`; Tauri crate all targets) and fmt: clean after one clippy fix.
- Real window (synthetic venue DXF): default archive created in `archives/` (3 files, 13 ko); custom absolute path created; second write to the same path refused ("existe déjà"); the zip lists `MANIFEST.txt`, `data/project.sqlite`, `sources/originals/SRC-…/venue.dxf` and `testzip()` is clean. Screenshots: project files `cablepath/e2e-2026-12-19-archive/`.
- Windows, macOS: NOT RUN.

## Known issues
- No "restore from archive" yet.
- Archives are not capped or deleted by the app (same rule as backups).
- Cloud disk filled up during the build (56 GB `target/`); `target/debug/incremental` was deleted. Use `CARGO_INCREMENTAL=0` in the cloud.

## Next step
Windows and macOS support stage (audit, CI matrix, macOS bundle), then §14 DXF annotation export.
