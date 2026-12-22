# Handoff: several drawings per project, stage B (core commands) — 2026-12-21
Owner: Claude. Scope: ADR-0011 stage B, core only, no UI and no Tauri command yet (priority change: stabilise).
Done: `ProjectWorkspace::add_drawing`, `activate_drawing`, `remove_drawing`; `import_drawing` keeps its replace-and-retrace behaviour (an already known drawing is just opened). Routes of other drawings are parked in `unrestored` with the reason "tracé sur le plan X : ouvrez-le": saved, never retraced, never given a length. Shared runs are filtered per drawing (`own_runs`). `WorkspaceStateDto.drawings` lists name, active, route and run counts (counts only). `open()` restores only the open drawing's routes.
Files: `crates/app-core/src/workspace.rs`, `crates/app-dto/src/lib.rs`, `crates/app-core/tests/multi_drawing.rs` (new, 2 tests).
Checks: app-core + app-dto + project-store tests 376 passed, 0 failed (374 existing unchanged + 2 new); clippy -D warnings on those crates and desktop-ui; wasm check of desktop-ui passes; fmt clean.
Limits: while another drawing is open, a parked drawing's cables appear unresolved in the cable list, takeoff and exports (never a guessed length). A project-wide takeoff across drawings needs every drawing's plan loaded: not built.
NOT RUN: Tauri crate (GTK libs missing in the cloud box; the three commands `ws_add_drawing`, `ws_activate_drawing`, `ws_remove_drawing` are not added), desktop-ui tests, real window, Windows, CRITIC review.
Next (stage C): the three Tauri wrappers, then the tab strip and a Drawing column in the cable list.
