# Handoff: drawing commands for the Tauri backend — 2026-12-22
Owner: Claude (thread "Add menu keyboard navigation and drawing tabs"). Scope: expose the ADR-0011 stage B core commands to the UI; no tab strip (held until the UI redesign lands; it will be a small separate component).
Done: Tauri commands `ws_add_drawing(path, copy)`, `ws_activate_drawing(sourceId)`, `ws_remove_drawing(sourceId)` registered next to `ws_import_drawing`; UI `api::ws_drawing_args`; the plan view state reset (zoom, picks, tool, selection, hidden layers) now also runs after add/activate, like after an import. Persistence of the drawing list and ownership is already in migration 22 (PR 152).
Files: `apps/desktop-tauri/src-tauri/src/lib.rs`, `apps/desktop-ui/src/{api,app}.rs`, `apps/desktop-ui/tests/workspace_ui.rs`.
Checks: Tauri crate compiles, clippy -D warnings clean, its 2 tests pass (built after installing GTK/WebKit dev packages in the cloud box and a throwaway empty `apps/desktop-ui/dist`, which is git-ignored); desktop-ui clippy, wasm check and the IPC argument test pass; fmt clean.
NOT RUN: the commands from a real window (no UI calls them yet), Windows, desktop-ui full test run, CRITIC review.
Next: the tab strip as a separate component calling these commands, plus a Drawing column in the cable list, after the UI redesign thread lands.
