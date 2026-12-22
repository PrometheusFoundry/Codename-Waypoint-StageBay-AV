# Flashback Player feature-parity matrix (spec §22, repository B)

Status: PROPOSED. Source: `ahmedibnmubeen-ops/flashback-player` @ `db654a7` (v1.3.0, own code, `UNLICENSED`), read README, `src/model.js`, `src/lights.js`, `src/patch.js`, `lib/dmx.js`, `docs/qlab5-parity.md`, `docs/process-split.md`, `docs/stage2-show-control.md`. Its 225 node tests were run in the sandbox: 225 pass.

Spec rule: Flashback keeps its original functionality; it is category C (repository integration), not an external app. How that is met, per ADR-0009: **BRIDGE** = Flashback keeps running and StageBay drives it over local OSC, so nothing is lost on day one; **PORT** = the logic moves into StageBay Rust crates (own code, so no licence issue) and is tested there; **KEEP** = stays in Flashback until a native player is decided in its own ADR.

Status words: DONE (merged and tested), BUILT (in an open draft PR, tested, not merged), NOT STARTED. Nothing here has been run against a real Flashback, real lamps, Windows or macOS.

| # | Flashback feature | StageBay workspace | How | Status |
|---|---|---|---|---|
| 1 | Cue list, standby, GO, Space, Esc panic, pause/resume | Show Control, Live | PORT (engine) + BRIDGE | BUILT: GO, standby, panic, pause not yet (`crates/showctl`) |
| 2 | Continue modes: auto-continue, auto-follow, pre/post wait | Show Control | PORT | BUILT (`showctl::cues`, 9 tests) |
| 3 | Cue numbers, colours, notes, arm/disarm | Show Control | PORT | BUILT: number, notes via name, arm/disarm; colours NOT STARTED |
| 4 | Memo, Wait cues | Show Control | PORT | BUILT |
| 5 | Light cue: channels, named fixtures, fade, keepalive | Show Control, Video & LED | PORT | BUILT (`showctl::channels/patch/lights`) |
| 6 | Lighting patch editor + validation, read-only dashboard | Show Control | PORT | Validation BUILT; editor and dashboard UI NOT STARTED |
| 7 | Art-Net and sACN output, local-network guard | Show Control | PORT (packets) + shell (socket) | Packets BUILT; sending BUILT (UDP, local network only, off by default, loopback-tested). UNVERIFIED on real gear |
| 8 | Network cue (OSC/text/hex over UDP/TCP) | Show Control, Media Server | PORT (`CueKind::Osc`) | Cue kind BUILT; OSC 1.0 UDP sender BUILT (local network, off by default, loopback-tested); TCP, text and hex NOT STARTED |
| 9 | OSC in: `/go`, `/cue/<n>/start`, queries, feedback to Companion | Show Control, Hardware control | PORT | Flashback's `/showplayer/...` feedback decoder and listener BUILT in core (loopback-tested); screen and Tauri wiring NOT STARTED; StageBay receiving `/go` itself NOT STARTED |
| 10 | MIDI in/out, MSC, MIDI file cue, MTC timecode out | Show Control | PORT | NOT STARTED |
| 11 | Group cues (together, sequence, playlist, random) | Show Control | PORT | NOT STARTED |
| 12 | Start/Stop/Pause/Devamp/GoTo/Load/Reset/Target/Arm cues | Show Control | PORT | NOT STARTED |
| 13 | Fade cue (level, opacity, curves) | Show Control | PORT | NOT STARTED |
| 14 | Script cue (isolated JS worker, off by default) | Show Control | KEEP (security surface) | NOT STARTED |
| 15 | Carts (grids, colours, multiplay, pop-out) | Playback, Show Control | PORT UI | NOT STARTED |
| 16 | Wall-clock and hotkey triggers | Show Control | PORT | NOT STARTED |
| 17 | Video cue: outputs, layers, fit, blend, corner pin, crop, effects | Media Server, Video & LED | KEEP + BRIDGE | NOT STARTED |
| 18 | Image, text, timer cues | Media Server, Live | BRIDGE; timer logic PORT (`timing`) | NOT STARTED |
| 19 | Multiple video outputs, test patterns, per-output backgrounds | Media Server | KEEP + BRIDGE (status) | NOT STARTED |
| 20 | Audio cue: trim, pan, loops, slices, gain automation, waveform | Audio | KEEP + BRIDGE | NOT STARTED |
| 21 | Audio effects (denoise, EQ, compressor, de-esser) and VST3 chain | Audio | KEEP | NOT STARTED |
| 22 | Media Tools: format check, automatic conversion (FFmpeg), sample rate | Media Server | KEEP; asset register PORT | Asset register NOT STARTED |
| 23 | Relink missing media, Collect and Package Show | Media Server | PORT with StageBay archive (ADR-0007) | NOT STARTED |
| 24 | Pre-show check (media, outputs, devices, playback test) | Show Control, Live | PORT (check list) + BRIDGE | NOT STARTED |
| 25 | Crash recovery, autosave, version history | Project | StageBay already has backups; show-level history NOT STARTED | partial |
| 26 | Process split, watchdog, covers on crash | Playback | KEEP (Flashback internal) | n/a |
| 27 | Logs and feedback report | Project | StageBay has its own | n/a |
| 28 | FR/EN interface | all | StageBay i18n | n/a |
| 29 | `.showplayer` file open/save | Media Server | BRIDGE: import/export cue list, format spike NOT STARTED | NOT STARTED |
| 30 | Windows + macOS | all | Both targets; macOS NOT RUN | NOT RUN |

## Parity gaps Flashback itself lists (from its `docs/qlab5-parity.md`)
Mic and camera cues, audio output patches (WASAPI/ASIO), per-cue level matrix, LTC, NDI/Spout, stage and surface model, edge blend, collaboration, fixture profiles, effects. These stay Flashback's roadmap; the bridge exposes them as targets and StageBay does not duplicate them.

## Rule
A row only moves to DONE with a merged PR, passing tests and, where hardware is involved, a recorded manual check. No row is claimed from this document alone.
