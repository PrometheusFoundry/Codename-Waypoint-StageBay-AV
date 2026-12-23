# Handoff: Media Server page as one QLab-style cue workspace, slice M1

Owner: Claude thread "Rebuild Media Server page as QLab-style cue UI". Date: 2026-12-23. Status labels as in CLAUDE.md.
Skills used: none invoked as tools; verification by cargo and a Chromium run.

## Scope
The Media Server page no longer opens straight onto the player. It is a cue workspace in the style of QLab and I MISS CUE:
desk (GO, pause, stop, time, next cue, macros, panic), an add/move/delete bar, the cue list, and an inspector for the selected cue.
The list is the project's own cue list (`showctl`), run by the same `ShowRunner` as the Cues page. A second pane, "Lecteur",
holds the full player (outputs, carts, effects, tools) until each of those has its own panel here.

## Files changed
- `apps/desktop-ui/src/media_server_ui.rs` (rewritten): panes, list, selection (kept across page rebuilds), inspector tabs.
- `apps/desktop-ui/cue-workspace.css` (new, `qw-` classes, tokens only) and its link in `index.html`.
- `apps/desktop-ui/src/media_cue_ui.rs`: `Field::File` (a new media cue starts without a file).
- `apps/desktop-ui/src/cue_ui.rs`, `live_ui.rs`: `kind_label`, `space_is_go` made `pub(crate)`. `shell.rs`: page gets the project.
- `apps/desktop-ui/src/i18n_en.rs`: English texts.

## Behaviour
- Add Audio, Video, Image, Note, Wait, Go to, Section under the selected cue (QLab style). Arrow keys move the selection, Enter sets standby, Space is GO.
- Inspector tabs by kind: Basics (number, name, pre-wait, duration, post-wait, continue, armed), Media (file, start, end, loops),
  Levels and fades (volume, fade in, fade out), Output (output, layer, opacity), Settings (light channels and fade, OSC address, go-to target).
- A refused value is shown and nothing is saved.

## Checks
- `cargo test -p cablepath-desktop-ui --lib media_server`: 7 pass (VERIFIED).
- Chromium run against the real core (`webhost` example, wasm built `--no-default-features --features tauri`): added six cue kinds, edited
  every tab, GO started cue 1 and moved standby to cue 2, no console errors (VERIFIED, synthetic data, screenshots in the thread).
- Full desktop-ui test list and clippy: see the PR description.
- NOT RUN: Windows, Tauri window, the Lecteur pane (the slot script needs the Tauri shell), real media playback of a cue from this list.

## Known issues and limits
- No player preview or output panel inside the Cues pane yet; outputs, carts, effects, MIDI, VST3, tools stay reachable only in Lecteur.
- No drag to reorder (buttons only), no colour flags, no per-cue hotkey or triggers, no groups or fades as cue kinds (matrix slices U2, U3).
- File is typed, not picked. Media duration is not read from the file.

## Next step
M2: preview and output panel beside the list (player output windows, blackout), then group, fade, start/stop cues from the matrix U2,
then carts and triggers. Windows run on the PC when it is free.

## Storage & Cleanup Report
- Disk before/after: NOT RUN (cloud). `target/` holds wasm and test builds; delete `target/debug/deps` executables over 20 MB if the disk fills.
- Removed: nothing. Skipped: cargo clean. Recommended: none.
