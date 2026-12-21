# GIDEON handoff: Show Control network output (slice 4)

Owner: GIDEON (thread "Plan Flashback and Media Server in StageBay"). Date: 2026-12-20. No sub-agents invoked.

## Scope
Send the Show Control lighting frames as Art-Net or sACN over UDP from the desktop shell.

## Files changed
- `crates/showctl/src/dmx.rs`: `is_local`, `Datagram`, `encode` (IPv4 literals on the local network only: private, loopback, link-local, broadcast, sACN multicast block; host names refused; empty host = Art-Net broadcast or sACN multicast).
- `crates/app-core/src/dmxout.rs`: `DmxSender` (std UDP, per-universe sequence, stable source id). New `AppError::Network`.
- `crates/app-dto`: `FrameDto`, `showcontrol::frame_dto`.
- `apps/desktop-tauri/src-tauri/src/lib.rs`: command `dmx_send`, lazily opened sender state.
- `apps/desktop-ui`: `api::dmx_send`, Cues page switch "Envoyer sur le réseau local (Art-Net / sACN)", OFF at every start; error line; English catalog entries.

## Decisions
- Default OFF, per session, never stored in the project: opening a show file can never start sending.
- Public addresses refused in the core, not only in the UI.
- Art-Net sequence 0 means "no sequencing", so the sender skips it.

## Checks
- showctl 27, app-core dmxout 3 (real loopback UDP), app-dto frame test, desktop-ui tests: all pass (VERIFIED, cloud Linux).
- clippy `-D warnings` native and wasm32 (tauri feature): clean. `cargo check -p cablepath-desktop-tauri`: passes.
- NOT RUN: real lamps/nodes, Art-Net/sACN receiver software, Windows, macOS, Tauri window, CRITIC review.

## Known issues
- Packet layouts follow the public specs but are UNVERIFIED against real equipment.
- Interface selection is the OS default; multi-NIC setups may need a chosen interface later.
- Network output errors show on the Cues page; no per-universe status yet.

## Next step
Slice 5: OSC bridge to Flashback (`/go`, `/cue/<n>/start`, `/showplayer/...` feedback) and the Media Server workspace.
