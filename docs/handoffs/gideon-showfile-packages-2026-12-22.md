# GIDEON handoff: department packages in the app layer (2026-12-22)

Owner: GIDEON (this session only; FORGE, ORACLE, CRITIC not invoked). Branch: claude/showfile-import-perms.

## Scope
`ProjectWorkspace::sf_export_package` and `sf_import_package` (app-core). Closes the ADR-0010 gap "package import is not checked against grants": the app-layer import checks Write on every revision's department, kind and record before anything is applied, and Manage when the package's department does not exist yet. Export needs Read on that department. Exports never replace a file. Import raises change notices (sweep). Conflicts stay stored, never overwritten.

## Files
crates/app-core/src/showfile.rs, workspace.rs (`exports_dir`), crates/app-dto/src/showfile.rs (`ImportReportDto`), crates/app-core/tests/showfile.rs (1 new test).

## Checks
- `cargo test -p cablepath-app-core --test showfile`: 7 passed, 0 failed (VERIFIED).
- clippy on app-core and app-dto: no warnings in changed code.
- NOT RUN: Tauri commands for these (none added; the Tauri crate cannot be compiled in the cloud), UI, two physical machines.
- Permissions remain app-enforced, not cryptographic.

## Next step
Wire `sf_export_package` / `sf_import_package` as Tauri commands and a Production screen button, built and checked on the PC.
