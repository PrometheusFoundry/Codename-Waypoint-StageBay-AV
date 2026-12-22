# ADR-0009: Flashback Player and the Media Server inside StageBay

- **Superseded in part by [ADR-0012](ADR-0012-flashback-inside-stagebay.md) (2026-12-22):** playback now runs inside StageBay instead of being bridged.
- Status: **PROPOSED**. GIDEON (this thread) starts building the first slices at once on Mubeen's instruction ("integrate all of those"); each slice is a draft PR. Mubeen can redirect at any time.
- Date: 2026-12-20
- Inputs read: `flashback-player` @ `db654a7` (v1.3.0, private, own code, `UNLICENSED`; cloned read-only, 225 node tests run: 225 pass), `docs/roadmap/master-spec-2026-12-20.md` (§6, 9, 10), `docs/design/integration-plan-2026-12-19.md`, `docs/handoffs/claude-ui-live-mode-2026-12-20.md`, ADR-0002, `crates/timing`.

## Context
Flashback Player is a cue-based show player (Electron + FFmpeg + Web Audio, ~11 k lines of JS). Cue types: audio, video, image, text, timer, fade, wait, group, start/stop/pause/devamp/goto/arm/disarm/load/target/reset, memo, MIDI, MIDI file, timecode (MTC out), network, script and light. It has carts, OSC in (UDP + TCP, `/showplayer/…`, `/cue/<n>/…`) with feedback for Companion, DMX out (Art-Net, sACN), a named-fixture lighting patch with a read-only dashboard, VST3 hosting, a hidden playback window split from the operator UI, crash recovery and a QLab 5 parity matrix (`docs/qlab5-parity.md`).

StageBay has a run of show (`crates/timing`, migration 15 `show_cues`: name and estimated duration), a Live workspace (clock, running cue, countdown) and two labelled concept layouts, Show Control and Media Server, with no engine. StageBay is Tauri 2 + Rust + Leptos, offline, deterministic, no network at runtime beyond the local network the operator configures.

## Options
| Option | For | Against |
|---|---|---|
| **A. Embed the Electron app** (spawn it, or ship it inside the installer) | Everything works on day one | Second runtime (~150 MB Chromium) beside WebView2; two UIs; two show-file formats; ADR-0002 rejected Electron; macOS sandbox and signing double; cue list would not be StageBay's data, so Live Mode, equipment and asset records could not share it |
| **B. Full Rust/Leptos port** of the whole player | One stack, one data model | Media decode, video outputs, VST3, FFmpeg conversion, Web Audio effects are the bulk of Flashback and have no Rust equivalent at the same quality; months of work before any show can run; high risk of a worse player |
| **C. Hybrid (recommended)**: port the control layer to Rust, keep Flashback as the playback engine behind a local protocol | StageBay owns cues, patch, lighting and Live Mode as normal project data; Flashback keeps what it does best (video, audio, VST); small, testable, offline; the same bridge also drives any OSC-capable server (Resolume, Companion) which is what spec §6 proposed ("control, not build") | Two programs on a show machine until a native player exists; bridge latency is local UDP (measure); needs a Flashback release with a documented OSC dictionary (it already has one) |

## Decision (PROPOSED): option C, in four layers
1. **`crates/showctl` (new, pure)**. Cue model for StageBay (stable ids, number, name, type, target, pre/post wait, continue mode, notes), a GO/standby engine driven by a caller-supplied clock, the lighting channel syntax, fixture patch and validation, fades and the universe state, and Art-Net / sACN packet builders. Ported from Flashback `src/lights.js`, `src/patch.js` and `lib/dmx.js` (own code, so no licence issue; packet layouts stay UNVERIFIED against real lamps). No I/O, no clock reads.
2. **Persistence**: forward-only migrations extend `show_cues` into a cue list (type, number, target, wait, patch rows). The existing run of show keeps loading as a list of "memo" cues with a duration. Nothing existing breaks.
3. **Show Control workspace**: cue list editor, standby marker, GO, patch editor, read-only lighting dashboard. **Live Mode** reads the same cue list, so its countdown and next cue come from real cues, and GO is the same command.
4. **Transport and bridge (Tauri shell)**: a UDP sender for DMX and an OSC client that talks to Flashback's existing `/cue/<n>/start`, `/showplayer/…` and feedback addresses, on a configured host and port, local network only by default. The **Media Server workspace** then holds: asset list (path, SHA-256, kind, duration, never altered), outputs and which player handles them, bridge status (connected, last feedback), and a "send show to Flashback" export (`.showplayer` file or OSC cue list), chosen after a spike.

A native Rust playback engine for audio and simple video is a later, separate ADR only if the bridge proves insufficient.

## Spec check (Mubeen, 2026-12-20, sections 21 to 25)
Section 22 makes Flashback Player a repository integration (category C): its original functionality must be kept and a feature-parity matrix kept. Option C meets that: logic that is StageBay's own domain (cues, lighting, OSC addressing, asset register) is **ported** into Rust crates; playback, effects and VST3 stay in Flashback and are **bridged** until a separate ADR decides otherwise. The matrix is `docs/design/flashback-parity-matrix-2026-12-20.md`. Section 23 warns against calling an integration a recreation: the Media Server workspace will say plainly when it is controlling Flashback rather than playing media itself.

## Shared project data (Mubeen, section 00, 2026-12-20)
Show Control and the Media Server are not a standalone player. They read and write the project database: cues live in the project (migration 17), Live Mode reads the same list, and the next slices link cue targets and outputs to existing signal-flow devices and equipment, and media to an asset register inside the project archive (ADR-0007). A fixture or output is entered once, and cable takeoff, signal flow and show control all see it.

## What is NOT claimed
- No playback works yet. Every slice states what was run; real lamps, real Flashback on the PC and macOS are **NOT RUN** until tested.
- No Flashback code is copied for anything but the lighting logic above, and nothing from QLab or other third parties.

## QLab parity gaps that stay in Flashback (from its own matrix)
Mic and camera cues, audio output patches (WASAPI/ASIO), per-cue level matrix, LTC, NDI/Spout, stage/surface model and edge blend, collaboration, fixture profiles and effects. StageBay does not duplicate these; the bridge exposes them as targets.

## Consequences
- StageBay gains a real cue list shared by Live Mode, labels and equipment records.
- Slices: (1) `showctl` core + tests; (2) cue/patch persistence and Show Control UI; (3) Live Mode on real cues with GO; (4) DMX out via the shell; (5) OSC bridge to Flashback and the Media Server workspace; (6) asset register.
- Risks: show-time latency over UDP, two-process crash behaviour, Flashback's `UNLICENSED` status (own code, fine for Mubeen's use; revisit before distributing to others).
