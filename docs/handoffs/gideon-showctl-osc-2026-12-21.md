# GIDEON handoff: OSC output to Flashback (slice 5a)

Owner: GIDEON (thread "Plan Flashback and Media Server in StageBay"). Date: 2026-12-21. No sub-agents invoked.

## Scope
OSC cues now reach Flashback: StageBay is the controller, Flashback stays the player (ADR-0009 BRIDGE). Output only; Flashback feedback (`/showplayer/...`) and the Media Server workspace are NOT STARTED.

## Files changed
- `crates/showctl/src/osc.rs`: OSC 1.0 message encoder (int32, float32, string typed from text), address validation, `FLASHBACK_PORT = 53100`.
- `crates/app-core/src/dmxout.rs`: `OscSender` (UDP; IPv4 literals on the local network only, empty host = this machine; broadcast refused).
- `apps/desktop-tauri/src-tauri/src/lib.rs`: command `osc_send`.
- `apps/desktop-ui`: `api::osc_send`; Cues page switch "Piloter Flashback (OSC, port 53100)", OFF at every start; English entries.
- Parity matrix row 8 updated.

## Checks
- showctl 31 tests (4 OSC), app-core loopback OSC test: pass. Clippy `-D warnings` native and wasm clean; `cargo check` of the Tauri crate passes (VERIFIED, cloud Linux).
- NOT RUN: a real Flashback receiving the messages, Windows, macOS, Tauri window.

## Known issues
- Destination is fixed to this machine, port 53100; per-project host/port needs a schema change (not done).
- A OSC cue with address Flashback does not know is simply ignored by Flashback; StageBay gets no confirmation yet.

## Next step
Run Flashback on the PC with its OSC input on and fire `/go` from a StageBay OSC cue; then OSC feedback in.
