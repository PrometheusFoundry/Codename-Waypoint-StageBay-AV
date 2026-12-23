# Handoff: Audio mixer page and Gear (modules and patch lists)

- Owner: Claude (project thread, Sonnet 5.5; the CLAUDE.md pin is Opus 5.5, unchanged). No named subagent took part.
- Date: 2026-12-22
- Status: PARTIALLY VERIFIED (Linux browser harness only; Tauri window, Windows, macOS, real console NOT RUN)

## Scope
1. `crates/audio` (pure): X32/M32 fader law, OSC codec, strip bank, replies applied to strips. 13 tests.
2. Audio page (`audio_ui.rs`): faders, pan, mute, names, family tabs, inspector. Edits strips locally only.
3. `crates/gear` (pure): items with modules and ports, patches (direction, same signal, one source per input), bulk patch module to module, patch list and CSV (formulas neutralised). 9 tests.
4. Gear page under System Design, saved with the project: migration 28 (`gear_project`, one JSON document), `Workspace::set_gear`, Tauri command `ws_set_gear`.

## Checks and outcomes
| Check | Outcome |
| --- | --- |
| audio, gear, app-core, project-store, desktop-ui (lib, render, i18n, gear_ui) tests, release | VERIFIED pass |
| clippy -D warnings (audio, gear, app-core, project-store, desktop-ui), fmt | VERIFIED clean |
| Real page in Chromium against the real core (webhost harness from PR 178): create project, add 2 devices, add modules, bulk patch 8 ports, refusal of a second source, reload keeps 8 patches | VERIFIED |
| Tauri crate compile of `ws_set_gear` | NOT RUN (GTK libraries missing in the cloud) |
| Console on the network, any real mixer | NOT RUN (no link is wired; OSC is UNVERIFIED against hardware) |

Found by the browser run and fixed: the Gear page lost its selected device on every save (page rebuilds), and an audio CSS class collided with the cable-path strip. The rebuild on each saved change probably affects other pages' local state (for example the LED page selection); not investigated.

## Known issues and next step
- Audio strips are not saved and there is no IP link: next is a UDP session in the Tauri layer (switch OFF at start, like OSC output) that sends `Bank::read_all`, keeps `/xremote` alive and feeds replies to `Bank::apply`.
- Gear has no catalog, no CSV file export (the CSV is on screen), no GearConnect-style drawing canvas, no per-cable link to the takeoff beyond a typed cable id.
- Migration number 28: check main before merging.
- A draft LED panel picker (catalog panels and custom panels for walls) is at `/mnt/project-files/led-panel-picker-draft.patch` for the LED thread.

## Console link over IP (branch claude/audio-console-link)

- `crates/app-core/src/audiolink.rs`: UDP link to an X32/M32 (port 10023). Accepts only private/local IPv4 literals; ignores datagrams from other hosts; sends `/xremote` every 8 s and reads every strip once on connect; writes fader, mute and pan.
- Tauri commands `audio_connect`, `audio_disconnect`, `audio_snapshot`, `audio_set`; state holds one link, none at start.
- Audio page: connection switch, OFF at every start; while on, the page polls every 250 ms and sends edits.
- VERIFIED: 3 loopback tests (address filter, foreign/junk datagrams, read + write against a fake console); desktop-ui tests; clippy -D warnings; wasm check; Tauri crate `cargo check`.
- NOT RUN: a real console, the browser harness (webhost has no audio commands), a real Tauri window. Protocol details are unverified against hardware.

## Lighting workspace (branch claude/lighting-workspace)

- `showctl::patch::universe_map`: slot map per universe with clash detection (pure, 1 test).
- `apps/desktop-ui/src/lighting_ui.rs`: new Lighting page in Show Control, before Cues: fixture list, a 512-channel grid per universe (clashes red), inspector to move a fixture (writes the Cues page patch, so both stay one patch). Styles in `lighting.css` (own file, linked from index.html), none in style.css.
- VERIFIED: showctl and desktop-ui tests, clippy -D warnings, wasm check. NOT RUN: browser/real window; GDTF/MVR fixture types are not used yet (the patch uses plain attribute lists); no fixture groups, 3D or plot.
- Equipment library to patch: the Lighting page lists every mode of the library's fixture types (GDTF import) and adds one at the first free channels of universe 1 (`showctl::patch::next_free`, `lighting_ui::fixture_from_mode`). The library keeps only a mode's channel count, so channels are named `Ch1..ChN` until renamed. NOT RUN: browser; MVR scene import into the patch; 3D/plot.
