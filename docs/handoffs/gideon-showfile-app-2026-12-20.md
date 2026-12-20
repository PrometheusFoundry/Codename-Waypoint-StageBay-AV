# Handoff: show file app layer

- Owner: GIDEON (Claude session). Date: 2026-12-20. Status: PARTIALLY VERIFIED.
- Scope: ADR-0010 phases 1-2 exposed to the UI: DTOs (`app-dto/src/showfile.rs`), `ProjectWorkspace` methods `showfile_state` and `sf_*` (`app-core/src/showfile.rs`), French error text for every show file refusal, nine Tauri commands (`sf_state`, `sf_create_master`, `sf_update_info`, `sf_add_department`, `sf_seed_templates`, `sf_update_department`, `sf_set_department_archived`, `sf_put_record`, `sf_delete_record`).
- Base: main after PR 142 (migrations 18 core, 19 departments).
- Checks: `cargo test -p cablepath-app-core` (3 new tests: no master created on open, full flow incl. reopen, French refusals and no partial writes) pass; clippy 0 warnings. NOT RUN: `cargo check` of the Tauri crate (this container lacks the GTK dev libraries), UI build, Windows, macOS. The Tauri commands copy the existing `ws_*` pattern but are unchecked by a compiler.
- Gaps: no UI yet (layout belongs to the UI thread); actor is passed by the caller (a local profile name), not authenticated.
- Next: phase 3, department packages and conflicts (pure rules in `showfile`, package format with SHA-256 manifest, staged preview, store import).
