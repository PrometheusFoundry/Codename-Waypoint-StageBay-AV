# Software audit: Flashback Player (mandatory repository B, category C)

- **Status:** PROPOSED. Docs only. Date 2026-12-20. Author: research thread, group B.
- **Subject:** `ahmedibnmubeen-ops/flashback-player`, Mubeen's own private Electron app (FL Medias). Read at commit `db654a7` (v1.3.0, `package.json` says `"license": "UNLICENSED"`, `"private": true`).
- **Class:** C, repository integration. Flashback keeps its original functionality; StageBay ports its control logic and bridges to the rest. The decision is ADR-0009 (`docs/decisions/ADR-0009-flashback-and-media-server.md`, hybrid option C).
- **Do not duplicate:** the 30-row parity matrix (PORT, BRIDGE, KEEP per feature) is in `docs/design/flashback-parity-matrix-2026-12-20.md`. It is in draft PR 120 and not yet on `main` when this audit was written. This audit adds the independent source read and the per-feature CSV in `docs/research/feature-matrix/flashback-player.csv`. Where the two disagree, the code wins and the difference is listed under "Discrepancies".

## Verification labels used
Source-code verified (I read the code), Documentation verified (README or docs in the repo only), Behaviour observed (none), Hands-on tested (none: the app was never launched, a cloud container has no display, no audio device and no media), Not yet verified.

**Reading the CSV:** `Development Status` describes StageBay's side. "In Progress" means the work exists in draft PRs 117 or 120 (`crates/showctl`, cue-list tables) and is not on `main`. "Not Started" means nothing is built in StageBay yet; Flashback itself already has the feature. `Verification` describes how well this audit knows Flashback's feature, not whether StageBay's port works.

## 1. What I did
| Step | Result |
|---|---|
| Shallow clone of the whole repo (private, read access granted by Mubeen's request) | VERIFIED, HEAD `db654a7` |
| Read in full or in the relevant parts: `README.md`, `docs/qlab5-parity.md`, `docs/process-split.md`, `docs/stage2-show-control.md`, `docs/script-cue-review.md`, `src/model.js`, `src/transport.js`, `src/lights.js`, `src/patch.js`, `src/timecode.js`, `src/midimap.js`, `src/oscaddr.js`, `src/outputs.js` (header, `pinMatrix`), `lib/osc.js`, `lib/dmx.js`, `lib/media.js`, `lib/versions.js`, `lib/vsthost.js` (header), `main.js` (IPC list, show open/save, OSC start) | Done. Not read line by line: `src/engine.js` (1445 lines), `src/app.js` (2092), `src/inspector.js`, `src/waveform.js`, `src/cart.js`, the audio worklets. Those rows say "Documentation verified". |
| `node --test tests/*.test.js` (Node v22.23.5) | 225 tests, 225 pass, 0 fail (VERIFIED, cloud Linux) |
| `npm test` as written in `package.json` (`node --test tests/`) | **FAILED** on this Node: `Cannot find module '/home/user/flashback-player/tests'`. The directory form is not accepted by this Node version. Use the glob form. Worth a one-line fix in that repo (not changed here). |
| Launch the app, play media, send real OSC, drive real lamps, Windows or macOS run | NOT RUN |

Size: about 9.5 k lines under `src/`, 0.9 k under `lib/`, 0.9 k in `main.js`, 31 test files.

## 2. Interface
Source: README (Documentation verified) and `src/index.html`, `src/styles.css` (present, not studied).
- Two pages. **EDIT** builds the show (cue list or cart grid, toolbar, inspector at the bottom). **SHOW** runs it (big GO, standby cue and notes, big countdown, Pause/Stop/Panic, Active Cues). Nothing is editable on SHOW. Ctrl+1 and Ctrl+2 switch.
- Left sidebar lists the Main Cue List and cart pages. Carts are grids up to 24 by 16 (README V10), squares linked to cues, feedback on the border (playing thick, paused dashed, standby coloured), four colour presets, pop-out window for a touchscreen.
- Inspector tabs per cue type are defined in `src/model.js` `TYPES[...].tabs`: Basics, Triggers, MIDI, Network, Lighting, Script, MIDI File, Timecode, Timer, Text & Style, Display & Geometry, Time & Loops, Audio, Audio Effects, VST3 Plugins, Video Effects, Square, Cart Settings.
- Scrub strip with waveform, jog and frame stepping, EDIT LOOP, EDIT FOLLOWS SHOW, Find (Ctrl+F), multi-select edit (changes apply to every selected cue and to children of selected groups), right-click Copy/Paste/Duplicate/Group/Ungroup/Delete.
- Dark UI, line icons, bundled Inter and JetBrains Mono (SIL OFL, README 1.2.0). French and English interface (README).
- Design decisions worth carrying into StageBay: edit and show pages are separate so an operator cannot edit by accident; played cues go grey until Reset; the next cue becomes standby automatically; a pre-show check is offered on entering SHOW (Enter skips it).

## 3. Functional inventory
The full per-feature list is the CSV (51 rows). Cue types in code (`src/model.js` `TYPES`): video, audio, image, text, timer, fade, wait, group, start, stop, pause, devamp, goto, memo, timecode, midifile, network, script, light, midi, arm, disarm, load, retarget, reset. That is 25 types.
- Playback: loops (seamless audio loops from memory, video loops with two alternating players per README V7), in/out points, rate with hold-pitch, slices with play counts (`slicePlan`), gain automation line, crossfade and fade-to-black transitions set on the outgoing cue, link-to-next, standby preload of the next video's first frame (README says measured 0 ms vs 34 to 63 ms cold; not re-measured).
- Show control: OSC in, MIDI in and MSC in, MIDI/MSC/SysEx out, network cue, MIDI file cue, MTC out, hotkey and wall-clock triggers, per-cue MIDI and timecode triggers.
- Lighting: light cue (channel levels, fade, keepalive), named fixture patch with validation, read-only dashboard, Art-Net and sACN output.
- Media: FFmpeg probe, automatic conversion on import, Media Tools, relink missing media, collect and package, 66-file compatibility check listed in the README (not re-run).
- Resilience: autosave, recovery copy every about 20 s, 30-entry version history, process split with watchdog (docs say sandbox-tested, rig test NOT RUN), crash covers, logs and feedback report.

## 4. Technical architecture
- **Runtime:** Electron (Chromium decode and Web Audio), Node main process. Electron is not in `package.json`; the README says it lives in `node_modules` and is fetched by a script with SHA-256 checks. Source: README "Start" (Documentation verified).
- **Process layout:** `docs/process-split.md` (ATLAS design plus CRITIC revisions). Hidden playback window owns the show replica, the engine (5 ms `setInterval` tick, `src/engine.js` line 113), output windows and audio; the UI window edits; one `MessageChannelMain` link; main process owns sockets (OSC, DMX, network cue), VST bridge and covers. Single points of failure the doc itself lists: Electron main process and the GPU process.
- **Outputs:** each output is a child `BrowserWindow` (`src/outputs.js`, `main.js` `output:place`) with `<video>`, `<img>` and text layers; corner pin is one CSS `matrix3d` from a homography (`pinMatrix`); preview uses `desktopCapturer` (`main.js` `output:source-id`).
- **Audio:** per-window `AudioContext` with `setSinkId` per cue device; DSP in AudioWorklets (`denoise-worklet.js`, `deess-worklet.js`, `sccomp-worklet.js`, `vst-worklet.js`); VST3 in a separate native helper `native/bin/sp-vsthost.exe` over length-prefixed stdio frames plus a `MessagePort` per insert (`lib/vsthost.js` header). **The helper's C++ source (`native/host/main.cpp`) and the bundled FFmpeg are not in the repository checkout** (`native/` is in `.gitignore`), so the VST host is NOT source-verified here.
- **Platform:** Windows first. `lib/media.js` has a macOS branch (Homebrew or bundled FFmpeg, `h264_videotoolbox`); the VST host is a Windows exe. macOS is NOT RUN.
- **Memory and threads:** undo history capped at 64 MB, waveforms streamed through FFmpeg (README V9), script cue in an isolated worker with a 1 s limit (`docs/script-cue-review.md`, status NOT REVIEWED by an independent person).
- **Dependencies:** no runtime npm dependencies declared in `package.json` (no `dependencies` block). OSC is hand-written (`lib/osc.js`, "no third-party dependencies").

## 5. Algorithms and calculations (what StageBay can re-derive and test independently)
| Algorithm | Where | Notes |
|---|---|---|
| OSC 1.0 parse and encode, bundles, depth and message limits (`MAX_DEPTH 8`, `MAX_MSGS 512`) | `lib/osc.js` | Types i f s d h T F N b. Timetags ignored: everything executes at once. Source-code verified |
| OSC address pattern matching (`? * [abc] [!x] {a,b}`) | `src/oscaddr.js` | Pure, own tests. Source-code verified |
| Art-Net OpDmx packet and sACN E1.31 packet layout | `lib/dmx.js` | Header comment says UNVERIFIED against real lighting gear. StageBay must test against a second implementation or a capture before trusting it |
| Light fades: linear interpolation per channel, last write wins, keepalive each second, trailing zero trimming | `src/lights.js` | Time is an argument, so it is testable. Source-code verified |
| Fixture patch validation: name rules, universe ranges per protocol, address plus channel count within 512, overlap detection | `src/patch.js` | Source-code verified |
| Timecode: frames to and from h:m:s:f for 24, 25, 29.97 drop-frame and 30; trigger fires only on a forward pass within `maxJump` | `src/timecode.js` | Drop-frame arithmetic is the kind of thing to re-derive independently. MTC piece layout UNVERIFIED per its header |
| MIDI decode and MSC decode (command table `go stop resume timed_go load set fire all_off restore reset go_off`) | `src/midimap.js` | MSC codes UNVERIFIED against the MSC spec per its header |
| Corner pin homography | `src/outputs.js` `pinMatrix` | Solves 8 unknowns from 4 point pairs, emits a CSS matrix3d. Same maths StageBay's Mapping Designer needs |
| Gain automation: linear in dB between points, flat outside | `src/model.js` `autoDb` | Source-code verified |
| Slice plan: clamp, drop slices under 10 ms, only the last slice may loop forever | `src/model.js` `slicePlan` | Source-code verified |
| Multi-step fade curve parser `x:y` pairs | `src/model.js` `parseCurve` | Source-code verified |
| Crop, feather and flip to CSS | `src/model.js` `cropStyle` | Source-code verified |
| Network guard: only this PC, the LAN, Art-Net broadcast and sACN multicast unless allowed | `lib/netsend.js`, `lib/dmx.js` | Security-relevant; keep the default |

## 6. File formats
- **Show file `.showplayer`:** plain JSON (`JSON.stringify(data, null, 2)`), written to a `.tmp` then renamed (`main.js` `show:save`). Top level `app: "Flashback Player"`, `version: 1`, `name`, `cues` (tree, groups hold `children`), carts, `settings` (outputs, patch, sample rate and so on). Media is stored as absolute `file` plus `fileRel` relative to the show file; on open the relative path wins if it exists. `model.normalize` fills fields added later so old shows keep opening. A single format `version: 1` is used for every release, so there is no migration chain: unknown cue types from newer builds are an open risk (the stage 2 doc flags it).
- **Autosave** `autosave.showplayer` and a recovery record in the user data folder; **versions** under `versions/<sha1 prefix>/<epoch>-<label>.json`, last 30 kept, 64 MB cap; **templates** capped at 100.
- **Waveform peaks** cached per file; converted media in a `Flashback Player Converted` folder next to the original (originals never changed).
- **StageBay mapping:** StageBay `show_cues` and the new cue-list tables (PR 120) hold the same ideas. Never assume `.showplayer` and StageBay's cue list are compatible: field names differ and there is no spec beyond the code. Import and export need a spike with real shows.

## 7. Integration and API
- **OSC in (UDP and TCP, default port 53100, feedback to 53101):** `/go /stop /panic /hardstop /pause /resume /togglepause /next /prev /select /reset /multiplay /loopall /blackout /pattern`, `/cue/<n>/start|stop|pause|devamp|select|load`, `/cue/<n>/timer/add|restart`, property writes and queries behind an off-by-default setting, `/cue_id/<id>`, wildcards. Every address also works under `/showplayer/` and `/flashback/`. Source-code verified for dispatch (`src/transport.js` lines 220 to 240) and parser; the full address list is partly from the README.
- **OSC out:** status addresses for Companion (`/showplayer/playhead/name`, `/active/remaining` and so on) sent by the playback window every 250 ms on change and everything every 5 s (docs/process-split.md step 4).
- **Network cue:** OSC, text or hex over UDP or TCP. **MIDI cue:** voice, MSC, SysEx via Web MIDI. **DMX:** Art-Net and sACN from the main process, rate limited (`dmx:send`).
- **Security posture:** OSC bind address and allow-list, property writes off by default, settings import never carries bind address, write access, allow-other-hosts or the script switch (`lib/settingsio.js`).
- **For StageBay (per ADR-0009):** bridge to these OSC addresses; do not invent addresses beyond the dictionary above. Round-trip latency over loopback UDP has not been measured.

## 8. Workflows (reconstructed from README and code, not run)
1. Create: drag media on the cue list; a cue is made per file; Media Tools converts what Chromium cannot play.
2. Configure: set output, levels, fades, loops; assign outputs to many cues at once.
3. Organise: groups, carts, cue numbers, colours, link-to-next.
4. Check: pre-show check (media, outputs, devices, optional dropped-frame test).
5. Run: SHOW page, Space for GO, Esc panic, OSC from Companion, feedback back to buttons.
6. Recover: crash recovery offer on next start, version history restore.
Open the same list in StageBay: a Live Mode countdown and next cue must read real cues, not a second copy.

## 9. What it does poorly or lacks (for StageBay to improve on)
Taken from the code and from `docs/qlab5-parity.md`; not opinions about quality.
- No Mic, Camera, LTC, NDI, Spout, stage/surface model, edge blend, per-cue level matrix beyond 2x2, audio output patch (WASAPI/ASIO), collaboration, fixture profiles or effects engine.
- Single machine, single operator; no multi-user project model.
- Show file has no schema version beyond `1`.
- Media identity is a path; there is no content hash, so a changed file with the same name is not noticed. StageBay's asset register (SHA-256) addresses this.
- Output windows are Chromium windows: frame pacing and display sync depend on Chromium. The doc lists "measure on show hardware" items as not done.
- Rig tests for the process split are NOT RUN per `docs/process-split.md`.
- `npm test` script fails on Node 22 (see section 1).

## 10. Licensing
Own code, `UNLICENSED` and private. Fine for Mubeen's own use. Revisit before any distribution to others (ADR-0009 already notes this). Bundled FFmpeg: the README says it is the same build as the YouTubeDownloader; its build flags and licence (LGPL or GPL) were NOT checked, and matter for redistribution. VST3 SDK is MIT per the README. VST is a Steinberg trademark. Fonts SIL OFL.

## 11. Discrepancies and open items
1. ADR-0009 records 225 passing Flashback tests; this run also gave 225 of 225. No discrepancy.
2. The parity matrix lists the `.showplayer` format spike as NOT STARTED. Section 6 here gives the structure read from the code; it is not a spike, because no real show file was available.
3. The parity matrix marks several rows BUILT in `crates/showctl`. That crate is in PR 117 and PR 120, not on `main` when this was written, so this audit does not count it as shipped.
4. No real `.showplayer` file, rig, lamps or second machine was available: every runtime claim in the README is Documentation verified only.

## 12. Next steps (proposals)
1. Provide one sanitised real `.showplayer` file so the import and export spike can start.
2. Fix the `npm test` script in the Flashback repo (one line) if Mubeen agrees.
3. Verify Art-Net and sACN packets against a capture or a second implementation.
4. Hands-on on Mubeen's PC: launch, send each OSC address, record latency. Until then every runtime row stays Not yet verified.
