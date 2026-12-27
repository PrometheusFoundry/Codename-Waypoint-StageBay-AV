# Handoff: lighting input monitor (ADR-0019 phase 5, first slice)

- Owner: Claude (cloud session). Date: 2026-12-27.
- Scope: hear Art-Net and sACN, list Art-Net nodes. Read only.

## Files changed
`showctl::dmxin` (pure parsers), `app-core/src/dmxwatch.rs`, Tauri `dmx_watch_start` / `stop` / `status`, DTOs, page `dmxmon_ui.rs` (Network workspace), English texts, `webhost` example.

## Behaviour
- Off at every start. Sends only ArtPoll (every 3 s), never levels.
- Art-Net on 6454; sACN on 5568, joining 16 multicast universes from the one typed. Ports are shared with other lighting programs where the system allows it.
- A sender silent for 10 s leaves the list. At most 256 entries. Local addresses only.
- Warns when two senders drive one universe. sACN priority is shown, not resolved.

## Checks
| Check | Result |
|---|---|
| tests: showctl, desktop-ui, app-dto | VERIFIED, 641 passed |
| `cargo test -p cablepath-app-core dmxwatch` (real sockets on loopback) | VERIFIED, 2 passed |
| Tauri check, wasm32 build | VERIFIED |
| Browser run with fake senders (Linux): universes, node, two-senders warning, stop | VERIFIED |
| Real lighting equipment, Windows (port sharing, firewall), macOS, workspace-wide suite | NOT RUN |

## Known limits
- Sharing port 6454 or 5568 with a running console program on Windows is UNVERIFIED.
- sACN universes outside the 16 joined are heard only if sent unicast.
- No link to the project patch yet (fixture names per channel).

## Next step
Show fixture names from the patch beside the channels; test with a real node. Art-Net/sACN levels are not recorded or saved.

## Storage & Cleanup Report
Disk before and after: about 23 GB free of 252 GB. Removed: nothing (cloud box, reclaimed with the session). Oversized: `target/`. Recommended: `cargo clean` before the next large build.
