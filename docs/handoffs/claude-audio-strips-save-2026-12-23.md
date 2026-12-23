# Audio strips are saved in the project

- Owner: Claude (Audio thread)
- Date: 2026-12-23
- Scope: the Audio page keeps its strips (names, fader, pan, mute, every `Proc::params()` value) in the project file and reloads them. Follows `claude-audio-mixer-2026-12-23.md`, which said nothing was saved.

## What it does
- One JSON document per project (`Scene`, format 1), stored in the new one-row table `audio_strips` (migration 38). Only strips that differ from a fresh console are written; solo is never written; unknown kinds, keys, duplicates, out-of-range numbers and non-finite values are refused with the old document kept.
- Core: `ProjectWorkspace::set_audio_strips(Option<&str>)` validates, stores the canonical form and returns the state (`WorkspaceStateDto.audio_strips`). Tauri command `ws_set_audio_strips`.
- Page: user edits (fader, pan, mute, any processing value, strip name) write the project half a second after the last edit, and once more when the page is left. A project document that changes (open, close, reload) is loaded into the strips. The console's own values (link polling) never trigger a save; when linked, the console wins at the next poll. No project open: the page stays local as before.
- Audio edits do not rebuild the other screens (the project body memo masks `audio_strips`).
- `cablepath-audio` gets an optional `serde` feature (the scene module); app-core and desktop-ui turn it on.

## Checks
| Check | Result |
|---|---|
| `cargo test -p cablepath-audio --features serde` (29, 5 new for the scene) | VERIFIED |
| `cargo test -p cablepath-project-store --test audio` and the four rewind tests (table added to their DROP lists) | VERIFIED |
| `cargo test -p cablepath-app-core --test audio_strips_doc` (store, reload, clear, bad documents refused) | VERIFIED |
| `cargo test -p cablepath-desktop-ui --lib --test i18n --test audio_ui`; wasm build (tauri feature); `cargo check -p cablepath-desktop-tauri`; clippy: nothing new | VERIFIED |
| Chromium against the real core (`webhost` example): set a fader, EQ flag and mute, reload the page, values come back | VERIFIED |
| Real Tauri window, Windows, real console | NOT RUN |
| Other desktop-ui test files (disk) | NOT RUN |

## Not done: meters, +48 and Solo on the wire
No source for the console's OSC addresses was reachable from this environment, so they would be from memory: not added. Phantom and solo stay local. Meters need a `/meters` subscription and blob decoding. Both want a real console to check.

## Next step
Run the page against a real X32/M32: confirm values, then add phantom (head-amp routing), solo bus and meters.
