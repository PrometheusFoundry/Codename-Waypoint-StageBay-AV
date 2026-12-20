# Handoff: show file phase 2 (departments)

- Owner: GIDEON (Claude session). Date: 2026-12-20. Status: PARTIALLY VERIFIED (store and pure-rule tests run in the cloud; no app command, UI, Windows or macOS run yet).
- Scope: ADR-0010 phase 2, store layer. User-creatable, editable, archivable departments with their own module list and an append-only history; built-in templates as seed data only.
- Stacked on `claude/showfile-phase1` (PR 142), itself on PR 137.
- Files: `crates/showfile/src/lib.rs` (department key and module checks, 9 templates, new errors), `crates/project-store/src/lib.rs` (migration 19), `crates/project-store/src/showfile.rs` (add, seed, update, archive, history, workspace view), `tests/showfile_departments.rs` (7 tests), phase 1 test adjusted (`add_department` now takes an actor; keys are lowercase).
- Decisions: templates are copied into ordinary rows (id `dept-<key>`), never referenced by logic; seeding is idempotent and all-or-nothing; archived departments keep records they own (still editable) but cannot receive new ones or moved-in ones; the department workspace is a read view over the authoritative rows (live counts per module, plus owned kinds no module lists); migration 19 backfills history for departments created by migration 17.
- Checks: `cargo test -p cablepath-showfile -p cablepath-project-store -p cablepath-app-core` pass; clippy 0 warnings; fmt clean. NOT RUN: Tauri/UI build, Windows, macOS.
- Known gaps: no app-core command, DTO or UI for departments yet; no permissions (a department head is not enforced); French/English names exist on rows, UI strings are not written.
- Next: app-core commands and DTOs (create master, departments, records), then a minimal Production section in the UI (the LED wall thread owns layout, so coordinate). Then phase 3, department packages.
