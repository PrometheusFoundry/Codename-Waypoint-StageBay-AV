# Handoff: Live Mode workspace — 2026-12-20
Owner: Claude. Scope: new "En direct / Live" workspace on the bottom bar. Big local clock, the running cue with its countdown, the next cue, and the cue list with now/done/todo states. The sidebar folds away while Live is open. Times come from `cablepath-timing` (`schedule`, `running`); `live_ui::live_state` is pure and tested.
Files: `src/live_ui.rs` (new), `workspace_state.rs` (Section::Live), `shell.rs`, `project_ui.rs` and `app.rs` (`show_start` shared with the Conduite card), `show_ui.rs`, `icons.rs`, `style.css`, `i18n_en.rs`, tests `live_ui.rs` and `render.rs`.
Checks: desktop-ui tests 222 passed, 0 failed; clippy -D warnings clean; wasm `--features tauri` check passes; fmt clean.
NOT RUN: the clock and ticking in a real window (clock is read only in the desktop build via js_sys; in a plain browser build the page says no clock is available), screenshot, Windows. The start time is per session (not saved with the project). No sound, cue triggering, or Flashback link.
Next: per-workspace layouts (Resolve-style), save pane widths and text size, live clock offset or manual start/stop if Mubeen wants them.
