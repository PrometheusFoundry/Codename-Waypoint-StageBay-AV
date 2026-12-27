# Handoff: Signal and Control Engine slice 2 (ADR-0019)

- Owner: Claude (cloud session). Date: 2026-12-27.
- Scope: NDI® discovery on the local network and the Sources page (Network workspace).

## Files changed
`crates/app-core/src/ndiwatch.rs` (new), `apps/desktop-ui/src/sources_ui.rs` and `tests/sources_ui.rs` (new), Tauri commands `ndi_start` / `ndi_stop` / `ndi_status`, DTOs, `Section::Sources`, English texts, `webhost` example (ndi commands), `socket2` as a direct dependency of app-core.

## Behaviour
- Off at every start. Optional network card address (local IPv4 only).
- Asks `_ndi._tcp` every 2 s; also listens on the mDNS group when the port can be shared. A source silent for 20 s leaves the list. At most 256 sources.
- Only replies from local addresses are read. Nothing is saved; no stream is opened.

## Dependency
`socket2` 0.6 (MIT OR Apache-2.0, already in Cargo.lock): std cannot choose the multicast network card or share port 5353. Offline.

## Checks
| Check | Result |
|---|---|
| tests: desktop-ui, app-dto, signalnet, liveops (after merging main) | VERIFIED, 532 passed |
| `cargo test -p cablepath-app-core ndiwatch` (fake sender on loopback, expiry, card refusal) | VERIFIED, 3 passed |
| `cargo check -p cablepath-desktop-tauri`, wasm32 build | VERIFIED |
| Browser run of the page with the real listener and a fake sender on the multicast group (Linux loopback) | VERIFIED: off at start, bad card refused, 2 sources listed, stays on across pages, stops |
| Real NDI sender, Windows (firewall prompt), real Tauri window, macOS | NOT RUN |
| Rest of app-core tests, workspace-wide suite | NOT RUN |

## Known limits
- A sender that splits its records over several packets would be missed (UNVERIFIED with real senders).
- NDI Discovery Server and other subnets are not covered.
- Routes (source to destination) are not editable or saved yet.

## Next step
PC test with a real NDI sender (agree a time with the Media Server and Flashback threads), then destinations from project gear plus saved routes (needs a migration number).

## Storage & Cleanup Report
Disk before: not measured. After: 46 GB free of 252 GB. Removed: nothing (cloud box, build under 30 GB). Oversized directories: NOT RUN. Recommended: none.
