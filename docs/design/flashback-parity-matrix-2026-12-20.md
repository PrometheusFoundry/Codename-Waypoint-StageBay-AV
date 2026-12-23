# Flashback Player feature-parity matrix (spec section 22, repository B)

Updated 2026-12-22 for ADR-0012: Flashback's own screens and engine run inside StageBay. Source: `flashback-player` @ `db654a7` (v1.3.0). The older table (bridge plan, ADR-0009) is in git history.

- **VERIFIED**: seen working inside StageBay's player on Linux. (C) = Chromium test, (F) = the test of every function in Chromium, `scripts/e2e/player-functions.js`, (W) = the real StageBay window, (T) = Rust test, (P) = on Mubeen's Windows PC.
- **IN, NOT RUN**: Flashback's code for it is in and everything it needs from the host is built, but nobody has tried it inside StageBay.
- **MISSING**: the host part is not built. The screen shows, and the function says it is not available.

**Only rows marked (P) have run on Windows. Nothing has run on macOS.**

| # | Flashback feature | Status in StageBay | Next |
|---|---|---|---|
| 1 | Operator screen: menus, toolbar, cue table, inspector, scrub, active cues, Edit and Show pages | VERIFIED (C, W, F, P), Edit and Show page | |
| 2 | GO, Space, Panic, standby moving on | VERIFIED (C, W) | |
| 3 | Pause all, stop all, reset cues, video black | VERIFIED (F) | |
| 4 | Video cue on an output window | VERIFIED (C) with WebM, (P) with a 1080p MP4, also while StageBay is minimised; H.264 1080p and HEVC 720p play without conversion, VERIFIED (P); ProRes needs Media Tools | |
| 5 | Audio cue and level meter | Level VERIFIED (C, P); nobody has listened to the speakers yet | Windows |
| 6 | Text cue on an output | VERIFIED (W) | |
| 7 | Image and timer cues | VERIFIED (F, P) | |
| 8 | Layers, fit, blend, corner pin, crop, video effects | Crop, blend, rotation, opacity, brightness and corner pin VERIFIED (F); the look of the other effects NOT RUN | |
| 9 | Fade, wait, group, start, stop, pause, devamp, go to, arm, disarm, load, target, reset, memo | VERIFIED (F, P), memo by adding it only | |
| 10 | Pre/post wait, auto-continue, auto-follow | VERIFIED (F, P), also crossfade to the next cue | |
| 11 | Trim, loops, slices, gain automation, waveform (browser decoder) | Trim, loops, slices, devamp and automation run VERIFIED (F), loops, slices and devamp also (P); waveform editing by mouse NOT RUN | |
| 12 | Audio effects (denoise, EQ, compressor, de-esser) | The whole chain runs and gives sound VERIFIED (F, P); nobody has judged the sound | |
| 13 | Audio device choice per output | Same list on both pages VERIFIED (C). WebView2 names outputs only after microphone access, so the player opens the microphone for an instant at start. A cue on a chosen output runs, without a question from Windows, VERIFIED (P); nobody listened. A device chosen in a show made with the installed Flashback has to be chosen again | Windows |
| 14 | Carts, hotkeys, pop-out cart window | VERIFIED (F, P), keys simulated | |
| 15 | Wall-clock and hotkey triggers | VERIFIED (F, P) | |
| 16 | MIDI in and out, MSC, MIDI file, MTC out | MIDI cue, MIDI file, timecode out, MIDI in as trigger VERIFIED (F) with pretend ports. The PC has no MIDI port, so only the empty list was seen there; MSC and real devices NOT RUN | Windows |
| 17 | Light cue, patch, dashboard, Art-Net, sACN | VERIFIED (T, C, W): a cue names lamps of the show's own patch or of the open StageBay project; one lighting output shared with the Cues page. The Lighting and Script tabs of the inspector, missing in Flashback, show here. Flashback also has no button to add a light or script cue; StageBay's toolbar has both, VERIFIED (F, P). Real lamps NOT RUN | Real lamps |
| 18 | Network cue (OSC, text, hex; UDP, TCP) | Sending VERIFIED (T, P) | |
| 19 | OSC in (UDP, TCP), allow list, replies, Companion feedback | UDP `/panic` VERIFIED (C, P); UDP, TCP and allow list VERIFIED (T); Companion NOT RUN | |
| 20 | Script cue | VERIFIED (F, P); off by default, as in Flashback | |
| 21 | Outputs: several windows, full screen on a chosen display, test patterns, identify | Window placement VERIFIED (W); full screen and a second display NOT RUN. Shows made in Flashback name displays differently: choose the display again in Settings | Windows |
| 22 | Unplugged display: hide, then restore | Rule VERIFIED (T); real unplugging NOT RUN | Windows |
| 23 | New, open, recent, save, save as | VERIFIED (C, T, W). Shows are saved as `.stagebay-media`; `.showplayer` shows open and keep their own file until "Save as". The save window's own type VERIFIED (P). Double-click from the file manager VERIFIED (W, by command line); the Windows registration by the installer NOT RUN | Windows |
| 24 | Autosave, crash-recovery copy, versions, templates | VERIFIED (T, F), versions and templates also (P). Versions and templates never opened in Flashback itself (a missing helper, `h`); `bridge.js` supplies it | |
| 25 | Relink missing media, collect and package | VERIFIED (T, F), package and reopen also (P) | |
| 26 | Pre-show check | VERIFIED (F, P): 30.0 fps, 0 of 90 frames dropped | |
| 27 | Settings, export and import of settings | Every tab opens and settings export VERIFIED (F); import rules VERIFIED (T) | |
| 28 | Save question when closing | VERIFIED (W, P): Don't Save on Windows; Cancel NOT RUN there | |
| 29 | Logs, feedback report, README | Log folder and Help VERIFIED (F); feedback report NOT RUN | |
| 30 | Keep the screens awake | Windows call compiles; NOT RUN | Windows |
| 31 | Media Tools: FFmpeg probe, conversion, thumbnails, fast waveforms, hardware encoder check | Probe, ProRes to H.264, thumbnail and waveform VERIFIED (T, C). On the PC: Media Tools screen, H.264 and HEVC hardware encoders, ProRes conversion and thumbnails VERIFIED (P), waveform PARTIALLY VERIFIED (P). FFmpeg itself is not in the installer: StageBay uses a `ffmpeg` folder beside it, the installed Flashback's copy, then PATH | Windows |
| 32 | Dropping files from Explorer on the list or a cart | Page side VERIFIED (C). PARTIALLY VERIFIED (P): WebView2 finds the full path of a simulated drop; a real drag from Explorer NOT RUN. The first drop after a start crashed StageBay's page every time (P, 5 of 5). Likely cause: the file was handed from the player's page to StageBay's own, another process. Now the player's page asks itself: 6 fresh starts and 5 more drops without a crash, full paths, VERIFIED (P). macOS MISSING | Windows |
| 33 | VST3 plug-ins and their windows | Finding, loading, sound through the chain and a helper crash VERIFIED (T, C) with a pretend helper. Flashback's real `sp-vsthost.exe` with Steinberg's AGain: scan, window, gain, crash of the helper, save and reopen VERIFIED (P). The sound went through StageBay's window thread and had short gaps: 1 in 60 s at rest, 3 while the window moved (P). It now has a link of its own on this computer (`link.rs`), VERIFIED (T, C); on Windows no gap in 60 s, at rest or while the window moves, VERIFIED (P). Commercial plug-ins NOT RUN. The helper is not in StageBay's installer: a `vst` folder beside StageBay, then the installed Flashback's copy. macOS MISSING, as in Flashback | Windows |
| 34 | Output preview on the operator screen | Page side VERIFIED (C) with a pretend picture. On Windows the first version FAILED (P): it copied the screen, so other programs lying on the output showed too. Now the output window draws itself: only the clip shows, also under another program, VERIFIED (P) with a 976x579 output; no frame of the output lost. It costs about a fifth of a processor core at 960x540 (was almost half), PARTIALLY VERIFIED (P) on a busy PC; 1920x1080 NOT RUN. Black while a cover is on it VERIFIED (T). macOS MISSING | Windows |
| 35 | Emergency blackout key (Ctrl+Shift+F12), black covers after a crash, freeze warning, playback apart from the operator screen | VERIFIED: key and covers on a second display (W), a page crash and reload (W), freeze warning, playback crash and screen crash (C, T). On Windows, three separate processes and the return of a crashed playback or operator page VERIFIED (P); covers and the key NOT RUN there. After a crash the operator screen keeps the show's file, and the next save goes there, VERIFIED (C, P). Restart of a frozen player (off by default) is Windows only, NOT RUN. The performance readout (`app:metrics`) answers empty: no Flashback screen uses it | Windows |
| 36 | English and French | Flashback itself is English only | Later |

A row moves to VERIFIED only with a test or a recorded manual check.

## Gaps Flashback itself lists (`docs/qlab5-parity.md`)
Mic and camera cues, WASAPI/ASIO output patches, per-cue level matrix, LTC, NDI/Spout, stage and surface model, edge blend, collaboration, fixture profiles and effects. These are not lost in StageBay; Flashback does not have them.
