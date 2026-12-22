# Handoff: Flashback inside StageBay, slice 1 (2026-12-22)

- Owner: GIDEON. No subagents.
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

## Slice 3 (same day): what must work when a page does not
- Slices 1 and 2 are merged (PR 183, PR 186).
- `crates/showplayer/src/health.rs` (port of `lib/watchdog.js`), `src/host/safety.rs` (blackout key, crash handling, preview picture), `player/covers.rs` and `player/win.rs` in the Tauri crate. New dependency `tauri-plugin-global-shortcut`.
- The playback page moved out of `host.html` to an address and process of its own.
- The preview does not use the browser's window capture, because WebView2 would show a chooser. Windows copies the output's part of the screen, 480 pixels wide, about 12 times a second.
- Checks: 47 crate tests; `player-browser.js` PASS, now with the preview, a 3 s hang of the operator screen (longest gap in playback timers 37 ms), the freeze warning, a playback crash and a screen crash; the real window on Linux with two displays: the key covers the second display and gives it back, and StageBay reloads itself after its web process is killed; clippy clean for Linux and the Windows target.
- NOT RUN: Windows, macOS. To check there: separate processes for the two pages, covers above a full-screen output, crash detection, the preview's cost on a 4K output.
- Next: slice 4, VST3.

### Windows test of slice 1 (commit 125c654, throwaway profile)
- VERIFIED: builds, the player shows, a 1080p MP4 plays at full speed on an output and keeps playing while StageBay is minimised, the meter moves, OSC `/panic` stops it, a show opens.
- FAILED, fixed here: once, right after a show was opened, its output closed and the cue stopped. Opening a show closes the outputs and opens them again under the same names, and the late close could hit the new window. That order is now fixed and tested in Chromium; the Windows recheck is NOT RUN.
- FAILED, fixed here: one Rust test expected `/` in a Windows path.
- Sound outputs had no names until microphone access was given. Fixed here, recheck NOT RUN.
- UNVERIFIED: the save question when closing on Windows. The show was saved, but no question was seen.
- Flashback `2b48716` differs from our `db654a7` copy by one default (OSC status to this computer, port 53101). Taken over in `store.rs`.

## Slice 4 (same day): VST3 plug-ins
- `crates/showplayer/src/vst.rs` ports `lib/vsthost.js`. The helper `sp-vsthost.exe` is found like FFmpeg; its C++ source is not in the Flashback repository, only described in its README.
- `Host::new` now takes `Tools` (folders for FFmpeg, the VST helper and plug-ins).
- `examples/pretend-vsthost.rs` stands in for the helper in tests: it halves the sound and can crash.
- Checks: 53 crate tests; `player-browser.js` PASS with a plug-in on a playing cue (level halved, no break in 3 s) and dry sound after the helper crashed.
- NOT RUN: the real helper, real plug-ins, plug-in windows, sound breaks on Windows.
- Next, decided by Mubeen on 2026-12-22 (repo audit, question 6): Flashback's light cues use StageBay's lighting patch and DMX sender (`showctl`) instead of `patch.js` and `lib/dmx.js`, with existing shows still working.

### Windows test of slice 2 (commit f16f381, throwaway profile)
- VERIFIED: the Media Tools screen with H.264 and HEVC hardware encoders, ProRes converted to H.264 on the Intel encoder, thumbnails, FFmpeg taken from the installed Flashback.
- PARTIALLY VERIFIED: waveform; a simulated drop, whose full path was found.
- UNKNOWN cause: once, the first drop came together with a crash of StageBay's page. It reloaded and offered the unsaved show. Repeats and crash records are asked for in the next Windows test, which is paused.

## Slice 5 (same day): light cues on StageBay's patch and one lighting output
- Slice 4 is merged (PR 194).
- `crates/showctl/src/wire.rs` is now the only sender. The Cues page (`app-core/dmxout.rs`) and Flashback (`net.rs`, `Light`) both use it. Their network rules stay as they were: IPv4 on the local network for the Cues page, Flashback's own setting for its cues. sACN source name: StageBay.
- Fixed on the way: a frame ended at the last lit channel, so a receiver could keep a channel that had just gone dark. Frames no longer get shorter.
- `host/light-patch.js` adds the project's fixtures to light cues, the patch window, the dashboard and the checks. The host reads them twice a second and never waits for a busy project.
- Flashback defect found: `model.js` leaves `light` and `script` out of its list of tabs, so these cues could not be edited. Corrected in `bridge.js`; Flashback's own source still has it.
- `serde_json` is now a direct dependency of the Tauri crate (already in the tree, MIT OR Apache-2.0, offline).
- Checks: 40 showctl and 55 showplayer tests, all app-core and Tauri crate tests; `player-browser.js` PASS with light cues on both patches; the real Linux window: a project's fixture reaches the player, both senders give one merged count, closing the project removes it; clippy clean for Linux and the Windows target.
- NOT RUN: Windows, macOS, real lamps or nodes.
- Next: the Windows test of slices 3, 4 and 5.

Skills used: superpowers:using-superpowers, anthropic-skills:verify (verdict: ready for review on Linux, Windows not run).

## Slice 6 (same day): StageBay's own show file and names
- Asked by Mubeen: the save window said "Flashback Player show".
- New type "StageBay Media show", `.stagebay-media`, registered by the installer (`tauri.conf.json`). A double-click opens the show in a new or a running StageBay. An unsaved show on offer after a crash is answered first.
- `.showplayer` shows open as before. A plain save stays in the old file; "Save as" makes a new one.
- The words "Flashback Player" are gone from the screens, output window titles and dialogs. Converted media goes in "StageBay Converted"; the old folder names are still recognised. The README of the Help menu says it is Flashback's manual.
- A test fails when an update of Flashback brings a new visible "Flashback Player".
- Checks: 58 showplayer tests, all desktop-ui tests, `player-browser.js` PASS, the real Linux window (start with a show, second start with an old show), clippy clean for Linux and the Windows target.
- NOT RUN: the save window and the double-click on Windows, the installer, macOS.
