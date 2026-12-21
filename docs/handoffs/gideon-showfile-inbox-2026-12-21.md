# Handoff: show file app layer for the change inbox, reports and grants

- Owner: GIDEON (this session only; FORGE, ORACLE, CRITIC not invoked). Date: 2026-12-21. No migration.
- `ProjectWorkspace`: `sf_change_inbox(person, dept, open_only)`, `sf_acknowledge(notification, outcome, person, note)` (needs Acknowledge on that department, closes once), `sf_export_report(person, dept, format, generated_at)` (CSV/XLSX/PDF into `<project>/exports/`, never replaces, needs Read), `showfile_state_for`, grants. Every record write or delete now runs the change sweep, so notices appear without a manual step. `sf_seed_templates` also seeds the starter dependency rules (idempotent).
- DTOs: `ChangeDto`, `ChangeNoticeDto`, `ChangeInboxDto`, `ReportFileDto`, `GrantDto`, `PermissionsDto`.
- Tauri commands (same pattern as `sf_state`): `sf_state_for`, `sf_permissions`, `sf_add_grant`, `sf_revoke_grant`, `sf_change_inbox`, `sf_acknowledge`, `sf_export_report`, registered in the handler list.
- Tests: 2 new in `app-core/tests/showfile.rs` (inbox + acknowledge with permissions; report files per scope).

## Checks
VERIFIED: cargo tests and clippy for showfile, project-store, app-core. NOT RUN: Tauri crate compile (no GTK libs in the cloud: the new commands are unbuilt), UI, Windows, macOS.

## Not built
Screens. The Leptos UI crate type-checks natively here but cannot be run or viewed (no wasm target, no display), and screens must fit the workspace/Section layout the UI thread is changing.

## Next step
Screens: Master dashboard, department workspace, change inbox, plan layers, reports. Needs a decision on which thread owns `apps/desktop-ui`.
