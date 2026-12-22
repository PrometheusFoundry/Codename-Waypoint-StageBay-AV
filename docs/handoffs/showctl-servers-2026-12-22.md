# Handoff: show control servers and cue types, slice S1 (pure `showctl`)

Owner: Claude thread "Build Resolume, Smode and OSC show control". Date: 2026-12-22.
Scope: ADR-0014 slice S, first increment. Pure crate work only: no storage, no network, no screen.

## Files
- `crates/showctl/src/servers/{mod,resolume,smode,sim}.rs` (new). `Cargo.toml` gains `serde`, `serde_json` (already in the workspace, both compile to wasm).
- `crates/showctl/src/cues.rs`: new `CueKind::{Server, GoTo, Countdown}`, `Continue::Link`, engine `jump`, `back`, `fire_macro`/`set_macro`, `notify_ended`, `link_waiting`, `panic_pause`, `stop_all`, `set_wall`, `find_number`, `take_notices`. `Eq` dropped from `Cue`, `CueKind`, `Fired` (an action can carry a float).
- Matrix rows M1 to M5, M10, M12 updated to "Part".

## Decisions
1. A cue keeps the server's own id plus the last label. Lookup is by id and kind, never by name: a rename or move is followed, a deletion is NOT FOUND and starts nothing. Same-name elements are offered (`candidates`), never applied.
2. Art-Net triggers are one channel (ON 255, OFF 0) returned as a DMX order; the app must send it through the one lighting sender (`showctl::wire`), not a second socket.
3. Resolume OFF on a clip clears its layer; OFF on a column disconnects all. OSC-only Resolume uses `osc:clip:L:C`, `osc:column:N`, `osc:layer:N` ids and cannot follow renames.
4. GO TO moves NEXT and restores state; with follow or continue it also starts the target (a loop). Countdown is armed by GO and starts the next cue; a clock countdown needs `set_wall`, otherwise it stops the chain and says so (never guesses a length). Link waits for the known length or `notify_ended`.
5. Jump restores the last action per element (clips, columns, layers, timelines, scenes, parameters, parameter states, triggers) and the lights as they ended, with no fade. Markers and OSC commands are triggers and are not restored.

## Sources
- Resolume REST: `https://resolume.com/docs/restapi/swagger.yaml` read 2026-12-22 (paths for connect by id, layer clear, disconnect-all, composition). Resolume OSC addresses mirror those paths: UNVERIFIED, no page confirming them was readable.
- Smode: the bridge script "Pont Smode" (his own code, bridge v16) and the I MISS CUE user manual for ports, ON/OFF rules, Link, Countdown, macros, GO TO, PANIC, STOP ALL.

## Checks
- `cargo test -p cablepath-showctl`: 75 passed (21 servers, 15 new engine). VERIFIED.
- `cargo clippy --workspace --all-targets --exclude cablepath-desktop-tauri -D warnings`, `cargo fmt --all`, `cargo test -p cablepath-app-dto -p cablepath-app-core`: pass. VERIFIED.
- wasm32 check of `cablepath-desktop-ui`: NOT RUN (target not installed in this container; CI runs it).
- Against real Resolume Arena, Smode, the bridge, Art-Net receivers: NOT RUN. Every order is UNVERIFIED on a real server.

## Assumptions to confirm against the real I MISS CUE (could not be run)
- BACK: the last GO'd cue becomes NEXT again with the state before it restored; GO replays it. It does not replay by itself.
- Smode timeline OFF = pause then reset; parameter ON = play, OFF = pause; scene activation via PATCH. From the bridge source, not from a run.

## Known issues, remaining work
- No storage yet: migrations 38 to 41 are unused. Next: server list and cue payload tables, DTOs, then a network client behind OFF-at-start switches limited to private addresses, then the Cues page (server panel, new cue kinds, GO TO box, BACK, macros) and the printable cue sheet.
- Show clock display and remaining time need `duration_s` from browse copied into the cue (`duration_ms`).

## Exact next step
Slice S2: add migration 38 (servers) and 39 (cue payload column), `ServerRecord`, DTO mapping in `app-dto/src/showcontrol.rs` for the new kinds, with round-trip tests.
