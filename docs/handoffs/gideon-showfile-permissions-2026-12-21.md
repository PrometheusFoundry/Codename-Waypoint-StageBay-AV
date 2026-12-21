# Handoff: show file permissions (phase 8)

- Owner: GIDEON (this session only; FORGE, ORACLE, CRITIC not invoked). Date: 2026-12-21.
- Migration 25 (`sf_grant`: revoke-once, no delete). Check main for the next free number before merging; 22 = ADR-0011 A, 23 = drawings, 24 = changes.

## Files
- `crates/showfile/src/perm.rs` (pure rules) and `tests/perm.rs` (6).
- `crates/project-store/src/permissions.rs`, `tests/permissions.rs` (5): `add_grant`, `revoke_grant`, `list_grants`, `can`, `require`, `permissions_open`.
- `crates/app-core/src/showfile.rs`: enforcement on manage and record writes, `showfile_state_for(person)`, `sf_permissions`, `sf_add_grant`, `sf_revoke_grant`; French refusal text. Test in `app-core/tests/showfile.rs`.
- `crates/app-dto/src/showfile.rs`: `GrantDto`, `PermissionsDto` (`cryptographic` always false).

## Honest limits
- Not authentication and not cryptographic: the person is a typed name; the SQLite file can be edited by hand. Every refusal message says it is enforced by the application only.
- Counts in the Master summary still include records a person cannot read.
- Sync/package import is not checked against grants (it is its own reviewed path).
- Acknowledge and report actions are not wired to grants yet (change inbox PR).
- Fixed role bundles; no custom roles.

## Checks
VERIFIED: cargo tests (showfile, project-store, app-core), clippy clean. NOT RUN: Tauri commands, UI, Windows, macOS.

## Next step
App commands and screens: Master dashboard, department workspaces, change inbox with acknowledge (enforce Acknowledge), plan layers, reports.
