# Handoff: resizable sidebar and details panes — 2026-12-20
Owner: Claude (thread "Build StageBay Resolve-style UI"). Scope: drag handles on the sidebar's right edge (180-360 px) and the details pane's left edge (240-520 px). Pointer drag, arrow keys (16 px), Home or double-click to reset; the centre keeps at least 420 px. The takeoff dock already had its own handle.
Files: `src/pane_resize.rs` (new), `workspace_state.rs`, `shell.rs`, `style.css` (CSS vars `--sb-w`, `--ctx-w`), `i18n_en.rs`, `tests/pane_resize.rs`.
Checks: desktop-ui tests 218 passed, 0 failed; clippy -D warnings clean; wasm `--features tauri` check passes; fmt clean.
NOT RUN: real drag in a window (pointer events are wasm-only), screenshot, Windows. Widths are not saved across restarts. Rearranging docked panes (drag to another position) is not built.
Next: Live Mode, then per-workspace layouts.
