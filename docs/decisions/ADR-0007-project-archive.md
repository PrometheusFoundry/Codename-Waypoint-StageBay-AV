# ADR-0007: Project archive (.zip) and the zip dependency

- Status: Accepted by GIDEON for the stage 13c draft PR (2026-12-19); AWAITING USER REVIEW at merge.
- Context: spec §13 asks for archives. A project is a folder (SQLite database, stored read-only originals, exports). Operators need one file to hand over or keep, and they need to know it is intact.
- Decision:
  - One `.zip` holds `data/project.sqlite` (a consistent `VACUUM INTO` copy that passes the backup check), `sources/originals/**`, `exports/**` and `MANIFEST.txt` (SHA-256 of every file, schema version). Backups and earlier archives are not included.
  - The archive is written to `<file>.part`, read back and checked against the manifest (no missing, extra or changed file; database passes the integrity check), then linked into place. An existing file is never replaced; a failed write leaves nothing behind.
  - Destination: the project's `archives/` folder, or an absolute `.zip` path that does not exist.
- Dependency: `zip` 7.4.0 (exact pin, `default-features = false`, `deflate` only).
  - Purpose: write and read the archive.
  - Licence: MIT. Pure Rust. Already in `Cargo.lock` (the export crate's tests use it), so no new crate version enters the build.
  - Offline: no network, no I/O beyond the files given. No telemetry.
  - Maintenance cost: a pinned version; upgrade by hand with the lockfile.
- Consequences: restoring from an archive (unzip as a new project, same checks as a backup restore) is not built yet. The database is held in memory once while it is verified (project databases are megabytes, not gigabytes).
