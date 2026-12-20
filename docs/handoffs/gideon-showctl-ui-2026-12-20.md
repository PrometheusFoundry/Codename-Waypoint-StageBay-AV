# Handoff: Show Control cues page (ADR-0009 slice 3b), 2026-12-20
Owner: GIDEON (thread "Plan Flashback and Media Server in StageBay", Sonnet 5.5; no sub-agents, no CRITIC review yet).
Scope: new page "Cues" in the Show Control workspace (before "En direct"): cue list (add memo, wait, light, OSC; arm/disarm; move; delete), per-cue and per-fixture problems, lighting patch editor, GO and Panic buttons driving `showctl::Engine` from the desktop clock, read-only lighting dashboard. Mapping DTO to showctl types moved to `cablepath_app_dto::showcontrol` so the screen and the backend share it.
Files: `apps/desktop-ui/src/cue_ui.rs` (new), `project_ui.rs`, `app.rs`, `shell.rs`, `workspace_state.rs`, `api.rs`, `i18n_en.rs`, `crates/app-dto/src/showcontrol.rs` (new), `crates/app-core/src/showcontrol.rs`, tests `tests/cue_ui.rs`, `tests/render.rs`.
Checks: desktop-ui tests 254 passed, 0 failed; clippy -D warnings clean on desktop-ui natively and for wasm32 with the tauri feature (compiles the clock and interval code). VERIFIED (Linux cloud).
NOT RUN: a real window (GO is disabled in a browser build, no clock), screenshot, Windows, macOS, English window check of the new page, any DMX or OSC sending. The page says "network output not connected": levels are displayed only.
Known gaps: editing a cue's fields in place (only add, arm, move, delete today), fixture protocol is always sACN in the form, engine rebuilds only when idle.
Next: slice 4, send the frames (UDP, local network only) from the Tauri shell; then OSC bridge to Flashback and the Media Server workspace.
Depends on PR 137 (stack consolidated onto main); merge 137 first.
