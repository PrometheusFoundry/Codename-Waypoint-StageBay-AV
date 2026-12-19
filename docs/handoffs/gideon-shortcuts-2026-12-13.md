# Handoff: configurable keyboard shortcuts (revamp stage 11b, spec §11)

- Owner: GIDEON (cloud session)
- Date: 2026-12-13
- Status: PARTIALLY VERIFIED. Unit, render and lint checks pass; the real Tauri window was NOT RUN. Merged as PR #51 (ffd8927).
- Objective: spec §11 configurable shortcuts with a conflict check, saved per computer.

## Verified accomplishments
- `apps/desktop-ui/src/keymap.rs` (new, pure): `Action`, `Chord`, `Keymap`. Rebindable: palette, sidebar, Select, Pan, zoom in/out, and every built palette command (not Measure/Duplicate/Split/Merge/Save).
- Fixed keys never bind: Échap, Entrée, Tab, Retour arrière, arrows, Espace, Ctrl+A/C/V/X/Z/Y, Alt+F4. Each refusal gives a French reason.
- Conflict: `bind` refuses; `bind_replacing` takes the key from its owner. The palette always keeps a key.
- AltGr (Ctrl+Alt) on a symbol is the symbol, so French `[` works.
- Saved text: header `# CablePath AV raccourcis v1`, only changed actions, `action.id=Chord Chord`. Bad lines are skipped and reported; a wrong header gives defaults and a warning.
- `app-core::prefs` (new): `load_text`/`save_text`, 16 KiB cap, temp file then rename. Tauri commands `load_shortcuts`/`save_shortcuts` write `<app config dir>/shortcuts.txt`. No new capability or plugin.
- Plan handler (`workspace.rs`) and global handler (`shell.rs`) dispatch through the keymap. A key whose command cannot run opens the palette on it with the reason.
- Palette chips, palette shortcut list and ribbon tooltips read the keymap; the catalogue's static `shortcut` field was removed.
- Réglages card `shortcuts_ui::ShortcutsCard`: record, Aucun, Par défaut, Tout réinitialiser, Remplacer/Annuler on conflict, load warnings.

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: 535 passed, 0 failed (+14: 10 keymap logic, 2 render, 2 prefs).
- clippy `-D warnings` (workspace all targets; wasm32 `--features tauri`) and fmt: clean.
- Tauri crate compile: NOT RUN (cloud lacks the built `desktop-ui/dist`; trunk and wasm-bindgen-cli install was interrupted by the user).
- Real window (record a key, conflict, reload persistence), Windows: NOT RUN.

## Known issues
- Ctrl+Z/Y not bound: the only backend undo removes the last route and has no redo.
- Space-pan and Tab panel cycling not done.
- Capture uses a focused button's keydown; untested in a real WebView.

## Next step
Run the window check (trunk build, `scripts/e2e`) and add a shortcuts screenshot; then spec §13 persistence (autosave status, crash recovery, backups, archives).
