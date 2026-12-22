# Handoff: Flashback inside StageBay, slice 1 (2026-12-22)

- Owner: GIDEON, thread "Integrate all of Flashback into StageBay". No subagents.
- Scope: ADR-0012, first working slice. Status: PARTIALLY VERIFIED (Linux only).

## Files
- New: `crates/showplayer` (host, bridge, Flashback's `src/` copied unchanged into `web/`), `apps/desktop-tauri/src-tauri/src/player.rs`, `apps/desktop-ui/flashback-slot.js`, `apps/desktop-ui/src/flashback_ui.rs`, `scripts/e2e/player-browser.js`, ADR-0012.
- Changed: Tauri `lib.rs`, `Cargo.toml`, `tauri.conf.json` (main window built in Rust, `frame-src`, `dragDropEnabled: false`); UI `shell.rs`, `concept_ui.rs`, `i18n_en.rs`, `index.html`; parity matrix; note on ADR-0009. `style.css` is untouched.

## Checks
| Check | Result |
|---|---|
| `cargo test -p cablepath-showplayer` | 35 passed |
| `cargo test -p cablepath-desktop-ui` (all), `-p cablepath-desktop-tauri` | passed |
| clippy `-D warnings` on showplayer and the Tauri crate | clean |
| `scripts/e2e/player-browser.js` (Chromium) | PASS: import, GO, moving picture on the output, audio level, OSC `/panic`, save |
| Real StageBay window (Xvfb, WebKitGTK) | Media Server shows Flashback; a text cue opens an output, keeps running through a page change, Panic stops it; closing asks to save |
| `cargo check --target x86_64-pc-windows-gnu` | compiles |
| Windows app, macOS, real projector, sound card, MIDI, lamps | **NOT RUN** |

## Known issues
- Rows marked MISSING in the parity matrix (FFmpeg, Explorer drop, VST3, preview, blackout key and crash covers).
- StageBay and the installed Flashback cannot both listen on OSC port 53100. The second one shows an error on its OSC badge.
- Two cue lists exist (StageBay Cues page and Flashback). Joining them is open.
- Playback speed with StageBay minimised is unproven on WebView2.

## Next step
Build on the Windows PC with a throwaway profile and walk rows 4, 5, 13, 16, 21, 22 and 30 of the matrix. Then PR 2: FFmpeg tools and dropping files.

Skills used: superpowers:using-superpowers, anthropic-skills:verify (verdict: ready for review on Linux, Windows not run).

## Slice 2 (same day): FFmpeg tools and dropped files
- `crates/showplayer/src/media.rs` ports `lib/media.js`. FFmpeg stays a separate program, found at run time; nothing is bundled. Shipping it with the StageBay installer is an open decision (download size, and the GPL terms of builds with x264).
- Dropped files: the page passes them to StageBay's own window, WebView2 gives their paths (`player.rs`), the page then repeats the drop for Flashback. New direct Windows dependencies `webview2-com` and `windows-core` were already in the tree.
- Checks: 41 crate tests (with a real ProRes conversion), `player-browser.js` PASS (drop, thumbnail, FFmpeg waveform added), clippy clean for Linux and the Windows target. Windows NOT RUN.
