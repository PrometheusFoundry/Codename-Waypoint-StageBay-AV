# GIDEON handoff: Flashback feedback in (slice 5b, core only)

Owner: GIDEON (thread "Plan Flashback and Media Server in StageBay"). Date: 2026-12-22. No sub-agents invoked.

## Scope
Read what Flashback reports about itself, in core and tests only (no UI or Tauri files, while the restyle is under way).

## Files changed
- `crates/showctl/src/oscin.rs`: OSC 1.0 decoder (messages and bundles, types i f s S d h T F N b; malformed packets refused) and `PlayerStatus` folding Flashback's `/showplayer/...` addresses (also `/flashback/...`): playhead, active cue, elapsed, remaining, count, state, blackout.
- `crates/app-core/src/dmxout.rs`: `OscListener` (non-blocking UDP, default 127.0.0.1:53101, local addresses only, counts dropped packets).
- Parity matrix row 9.

## Checks
- showctl 35 tests (4 new), app-core loopback feedback test: pass. Clippy `-D warnings` on both crates: clean (VERIFIED, cloud Linux).
- NOT RUN: a real Flashback sending feedback, Windows, macOS, Tauri/UI wiring.

## Notes
- Flashback sends feedback to the host and port set in its OSC settings (defaults: empty host, port 53101), so the operator must set that to this machine.
- Packet-size/format follows `lib/osc.js` of Flashback at db654a7; UNVERIFIED against a live instance.

## Next step
When the UI restyle lands: poll the listener from the Tauri shell and show "Flashback: état / cue actif" on the Cues page and Live Mode; then the real PC check with Flashback.
