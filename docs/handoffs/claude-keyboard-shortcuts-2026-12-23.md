# Handoff: keyboard shortcut system

Owner: Claude (thread "Build StageBay keyboard shortcut system"). Date: 2026-12-23. Branch: `claude/project-thread-ere330`.
Skills used: none invoked (superpowers/verify not run as skills; checks run by hand). Agents: none delegated.

## Scope
Mubeen asked for a full shortcut system. The audit found one already exists (keymap.rs, stage 11b: registry, conflicts, reserved keys, per-computer file, Mac labels, palette chips, Réglages card). Work extends it; nothing was rewritten.

## Files changed
- `apps/desktop-ui/src/keymap.rs`: new actions NextSpace/PrevSpace, Ctrl+Tab allowed, `Chord::from_key_event` (Alt+digit by physical key), new defaults, `dispatch` keeps clipboard/undo chords for text fields.
- `apps/desktop-ui/src/palette.rs`: 8 commands (6 workspace pages, shortcut list, take back last cable), `can_undo` in `PaletteContext`.
- `apps/desktop-ui/src/shell.rs`, `workspace.rs`, `shortcuts_ui.rs`, `workspace_state.rs`: dispatch of the new actions, `help_open` guard, overlay mounted.
- New `apps/desktop-ui/src/shortcut_help.rs` (reference overlay, pure `reference()`), CSS in `style.css`, English texts in `i18n_en.rs`.
- Tests: `tests/keymap.rs` (updated and extended), `tests/palette.rs` (updated), new `tests/help.rs`.
- Docs: `docs/keyboard-shortcuts.md`. `ctx_menu.rs` NOT touched (another thread checks it).

## Checks
- `cargo test -p cablepath-desktop-ui`: all pass (new: workspace keys on QWERTY/Mac/AZERTY, requested defaults, typing protection, Mac labels, reference rows/search/overlay). VERIFIED.
- `cargo clippy -p cablepath-desktop-ui --all-targets -- -D warnings`, and the wasm32 `tauri` feature build: clean. `cargo fmt --check`: clean. VERIFIED.
- Real key presses in the Tauri window (Windows or Mac), Ctrl+Tab and Ctrl+N/P/Shift+F being delivered by WebView2, Live Mode GO with the overlay: NOT RUN.
- Tauri crate not built (no change there).

## Known issues and remaining work
- Ctrl+S opens the palette on "Enregistrer" with its reason (autosave); no toast exists.
- Omitted shortcuts and why: see docs/keyboard-shortcuts.md. Profile import/export not built.
- Palette has no group headings (each row shows its group label).
- Exact next step: Windows walkthrough of the keys in docs/keyboard-shortcuts.md, especially Ctrl+Tab and Alt+digit.

## Storage & Cleanup Report
- Disk before session: 8.9 GB used of 252 GB (cloud container, no prior build). After: about 13 GB used, 57 GB free in the allowance.
- Storage recovered: none. Build artifacts removed: none. `target/` is 3.2 GB (below the 5 GB flag); kept for the next compile.
- Remaining oversized directories: none. Cleanup skipped: all (cloud session, target is a useful cache).
- Recommended: none now.
