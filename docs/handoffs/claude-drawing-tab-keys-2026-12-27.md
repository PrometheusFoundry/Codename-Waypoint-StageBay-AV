# Handoff: drawing tab strip, keyboard switching

- Owner: Claude. No other agent took part.
- Date: 2026-12-27. Status: PARTIALLY VERIFIED (host tests and wasm compile; no real window, Windows or macOS).

## Scope
The tab strip (PR 174), the "Plan" column and project-wide totals (PR 175) were already on main, so the held "stage C" was done. The one gap left in the 2026-12-22 handoff was "no keyboard shortcut for tabs". This adds it through the single registry (`keymap.rs`), no new listener.

## Files changed
- `apps/desktop-ui/src/keymap.rs`: `Action::NextDrawing` / `PrevDrawing` (ids `drawing.next`, `drawing.prev`, global), default Ctrl+Alt+PageDown / Ctrl+Alt+PageUp (Cmd+Option on a Mac).
- `apps/desktop-ui/src/drawing_tabs.rs`: pure `neighbour()` (wraps; nothing with fewer than two drawings or no open one).
- `apps/desktop-ui/src/shell.rs`: handles the actions; ignored while a project call is running, like a click on a tab.
- `apps/desktop-ui/src/i18n_en.rs`, `docs/keyboard-shortcuts.md`, tests in `tests/keymap.rs` and `tests/drawing_tabs.rs`.

## Checks and outcomes
- VERIFIED: `cargo test -p cablepath-desktop-ui` (all pass, incl. i18n catalog and the settings card row count); `cargo fmt --check`; `cargo check --target wasm32-unknown-unknown`.
- NOT RUN: clippy `-D warnings` clean (main already fails it in gear_catalog.rs, media_server_ui.rs, project_ui.rs, show_run.rs, cablepath-liveops; none touched here); Tauri crate build; real-window key press; Windows, macOS.
- Not checked: that Ctrl+Alt+PageDown is free in the webview on Windows with a French keyboard (rebindable in Réglages).

## Known issues
- ADR-0011 header still says PROPOSED although its core is merged; acceptance is Mubeen's call, left untouched.
- Tabs cannot be reordered.

## Next step
Press the keys in a real window with two drawings; decide ADR-0011 status.

## Storage & Cleanup Report
- Disk before: 57G free of 252G (measured after first build, not at session start: UNVERIFIED for the true start).
- Disk after: see below, `target` about 3.5 GB at last check.
- Storage recovered: none; build artifacts kept to preserve the dependency cache.
- Remaining oversized directories: none over 5 GB.
- Skipped: no cleanup (cloud session, cache is useful for the next build).
- Recommended: none.
