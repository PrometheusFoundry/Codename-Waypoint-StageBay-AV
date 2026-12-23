# Handoff: rigging document and app-core adapter (slice R, part 2)

- Owner: GIDEON thread "Build rigging, projector and LED calculations" (Sonnet 5.5; no named specialist agent invoked)
- Date: 2026-12-22. Branch `claude/rigging-persist`, based on main 4d6666d.

## Scope
- Migration 32 (next free number; reserved gaps do not work with the store): table `rigging_project`, one JSON document, same pattern as `gear_project`. `ProjectStore::save_rigging` / `load_rigging`.
- `cablepath_rigging::project`: `RiggingProject` (projector setups, camera setups, hoist groups), `analyze` returns a `Report` with every result, status and notice.
- app-core: `ProjectWorkspace::set_rigging` (parse, check format, store canonical JSON; refused text stores nothing), `rigging_report`; `WorkspaceStateDto.rigging`.
- Upgrade-fixture tests (changes, showfile, showfile_departments, cuelist) now also drop `rigging_project`.

## Checks
- VERIFIED (Linux): tests of rigging (with serde), project-store, app-core all pass (new `rigging_doc` test: refuse, store, reopen, analyse); clippy `-D warnings` and fmt on those crates.
- NOT RUN: desktop-ui and Tauri builds (no Tauri command added yet), Windows, macOS.

## Next step
Tauri commands `ws_set_rigging` and `ws_rigging_report`, then a UI page after the reskin. Notice wording still needs Mubeen's explicit approval (his "go" was read as covering it; confirm).
