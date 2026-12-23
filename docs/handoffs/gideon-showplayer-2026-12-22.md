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

## Slice 7 (same day): what the Windows test found

Owner: GIDEON. Status: PARTIALLY VERIFIED (the fixes themselves are not yet run on Windows).

Windows test of slices 3 and 4 at 447ca4c, WebView2 159, test build with its own identifier and synthetic media:

| Check | Result |
|---|---|
| Crate tests on Windows (53) | VERIFIED |
| Cue keeps playing while StageBay's pages change (10 times) | VERIFIED |
| Sound outputs named, no question, cue on another device | VERIFIED, nobody listened |
| StageBay, operator page and playback page in three processes | VERIFIED |
| Playback process ended: comes back with its output | VERIFIED |
| Operator process ended: cue goes on, page comes back | PARTIALLY VERIFIED: title fell back to "Untitled Show", no message box seen |
| Output preview | FAILED: showed other programs lying on the output |
| First file dropped after a start (simulated drag) | FAILED: StageBay's page crashed, 5 of 5; none of 20 later drops did |
| Close with an unsaved show, Don't Save | VERIFIED |
| Real VST3 helper with AGain | VERIFIED, short gaps in the sound while the StageBay window is moved |
| Blackout key and covers, real Explorer drag, installer | NOT RUN |

Once the test app was gone after standing idle; cause UNKNOWN.

Fixes:

- Preview (`player/win.rs`): the output window draws itself (`PrintWindow`), the screen is never copied. During a blackout the preview is black too.
- Drops: the player's page gives the files to WebView2 itself (frame messages); they no longer pass through StageBay's page. The cause is a hypothesis until the retest on Windows.
- Operator page after a crash: the host keeps the show's file name, so the next save goes to the same file. The message box is gone: it would hold the operator back from GO, and the new page says itself that it picked the show up.

Checks: 59 crate tests, `scripts/e2e/player-browser.js` PASS (file name after a screen crash included), clippy on Linux and for the Windows target. NOT RUN: Windows, macOS.
Known: sound through plug-ins passes the window's thread, so moving the window can break it.
Next: retest the preview, the first drop and the name on Windows; blackout key on a free display.
Skills: systematic-debugging, verify.

## Slice 7, Windows retest (86a7b75, same day)

Status: VERIFIED, within the limits below.

- First dropped file: 6 fresh starts and 5 drops in a warm app (accents, Japanese), no crash, full paths. Before: 5 crashes of 5. The drags are simulated; a real Explorer drag is NOT RUN.
- Preview: moving picture, no trace of a program lying on the output, complete when the output is partly off screen. 976x579 output: 23 to 37 ms a picture, processor use from 52% to 97% of one core. Output page: no lost video frame of 968, three gaps of up to 29 ms in 30 s (none without the preview).
- Because of that cost the preview now rests three times as long as a picture took (`bridge.js`). The effect on Windows and larger outputs are NOT RUN.
- Operator page ended: cue goes on, page back after 1.2 s with the file name and the unsaved edit; Ctrl+S saves to the same file; no message box.
- Save as: one type, "StageBay Media show", no "Flashback" in the window.
- Still NOT RUN: blackout key on Windows, real Explorer drag, installer, macOS, lamps.

## Slice 8 (2026-12-23): every function tried

Owner: GIDEON. Status: VERIFIED in Chromium on Linux; Windows NOT RUN for this slice.

- New `scripts/e2e/player-functions.js`: 32 checks over the functions nobody had tried inside StageBay (all cue types, fades, continue modes, groups, carts and the cart window, triggers, MIDI, scripts, versions, templates, relink, package, pre-show check, settings, outputs). One failure does not stop the rest; an argument runs only the checks whose name holds it. MIDI ports, windows and dialogs are pretend.
- Defects found, all three also in Flashback's own source, fixed in `host/bridge.js`:
  - Save Version, Versions, Save as Template and Insert Template did nothing: `versionsui.js` calls a helper `h` that no file shares.
  - No button or menu adds a Light cue or a Script cue. The toolbar now has both.
- Checks: 32 of 32 functions, `player-browser.js` PASS, 59 crate tests.
- NOT RUN: Windows, macOS, real MIDI devices, listening to the sound, waveform editing by mouse.
- Next: the same functions on Windows with the current version, then the plug-in sound while the window moves.

## Slice 8, Windows (b2fa756, 2026-12-23)

Status: VERIFIED for the functions below, WebView2 159, synthetic media, test build of its own.

- Light and Script buttons, versions, templates, 12 groups of cue types, carts, hotkeys, wall clock, native H.264 and HEVC, the full sound chain, pre-show check, package and reopen: all work.
- MIDI: the PC has no port. Preview at 960x540: about 20% of one core (was 45%), no output frame lost; the PC was busy, so PARTIALLY VERIFIED.
- Plug-in sound (AGain, 60 s): 1 gap at rest, 3 while the window moves. Every gap follows a slow sound request (18 to 85 ms; half of them take 3 ms).
- One crash, not reproduced: after about 55 minutes, during a plug-in test at rest, the playback page stopped answering and WebView2 ended (0x80000003 in `msedge.dll`). StageBay itself stayed alive. Cause UNKNOWN.
- NOT RUN: Explorer drag by hand, physical keyboard, MIDI out, 1080p preview, blackout key, installer, macOS, lamps, listening.

## Slice 9 (2026-12-23): plug-in sound on a link of its own

Owner: GIDEON. Status: PARTIALLY VERIFIED (Linux only).

- `link.rs`: a WebSocket on 127.0.0.1, with a random key and an origin check. `host/vst-link.js`: a worker in the playback page takes the sound from the audio thread, so neither the page's own thread nor the window's is on the way. If the link does not open, the same worker uses the old requests and the log says so.
- `player.rs`: Chromium's question before a page may reach this computer is off for the player.
- New dependency: `docs/third-party/tungstenite.md`.
- Checks: 59 crate tests (stranger, wrong key, closed port, end of the helper), `player-browser.js` PASS over both ways with 0 gaps, `player-functions.js` 32 of 32, clippy on Linux and for the Windows target.
- NOT RUN: Windows, a real plug-in over the link.
- Next: on Windows, count the gaps at rest and while the window moves, check that no question appears, and run for more than an hour to look for the crash.
- Skills: verify. SpannerCG is not available here; the source was read directly.

## Slice 10 (2026-12-23): first opening of the page

Owner: GIDEON. Status: PARTIALLY VERIFIED (Linux; the questions are Windows only and NOT RUN).

- Plug-in sound of slice 9 on Windows (7a0878a, AGain): VERIFIED. No gap in 2 x 60 s at rest nor in 2 x 60 s while the window moves (before: 1, 1 and 3), no sound request through the window, the old way works when the link is refused, a helper that ends leaves the cue dry and comes back with the next cue.
- A Windows walkthrough of main found two defects:
  - The microphone and then the MIDI question of the web view stayed over StageBay. `player/win.rs` answers them now for StageBay's own page too, which the web view may name instead of the player's page (likely cause, not proven), and for the MIDI question without a kind. Any other question goes in the player's log.
  - The page was black while the player loaded. The slot now says "Loading the media server..." until the player is there, at most 20 s.
- Long playback on Windows: the operator screen's process grew by about 22 MB a minute over 41 minutes (60 to 874 MB); its JavaScript memory stayed at 4 MB, every other process was flat. It may be the cause of the crash after 55 minutes, not proven. Chromium on Linux does not show it: 14 minutes with a plug-in, without one and idle, 10 with the page hidden or a debugger attached, and 6 with the preview on all stay flat. OPEN, to be narrowed down on Windows.
- Checks: `player-browser.js` PASS with the loading text, the i18n tests, clippy for Linux and the Windows target.

## Slice 11 (2026-12-23): the page stayed blank after slice 10

Owner: GIDEON. Status: VERIFIED in the real StageBay window on Linux; Windows NOT RUN.

- #246 broke the Media Server page: the player did not start. StageBay's framework keeps a comment node inside `<flashback-slot>`; the loading text was looked for in the first child and so in that comment. The browser test has a slot of its own without such a node, so it passed. Found on Windows.
- The slot now keeps its own element. The test page has the comment node too.
- Rule from this: a change to `flashback-slot.js` or `flashback_ui.rs` is run in a real StageBay window before its pull request, not only in `player-browser.js`.
- Checks: real window with the built UI: loading text at 13 ms, player in place at 244 ms, both pages ready, no script error, Space goes to the player; `player-browser.js` PASS.
- The microphone and MIDI questions named `http://tauri.localhost`, StageBay's own page, as slice 10 assumed. Its fix on Windows is still NOT RUN.
