# Handoff: Signal and Control Engine slice 1 (ADR-0019)

- Owner: Claude (cloud session). Date: 2026-12-27.
- Scope: pure `crates/signalnet`: NDI mDNS reader and query, destinations, routes, findings. ADR-0019, NDI licence note.

## Files changed
`crates/signalnet/*` (new), `Cargo.toml`, `Cargo.lock`, `docs/decisions/ADR-0019-signal-and-control-engine.md`, `THIRD-PARTY-NOTICES.md`.

## Checks
| Check | Result |
|---|---|
| `cargo test -p cablepath-signalnet` | VERIFIED, 10 passed (synthetic packets, truncation at every length, pointer loop) |
| `cargo clippy -p cablepath-signalnet --all-targets`, fmt | VERIFIED clean |
| Real NDI sender on a real network, Windows | NOT RUN |
| UI, host command, migration, workspace-wide tests | NOT RUN (not built) |
| Full NDI SDK agreement | UNVERIFIED (only the public docs pages read) |

## Decisions
No SDK file used. No migration taken (next free is after 46 reserved by lower thirds; slides at 47+).

## Next step
Host command that sends `ndi_query()` over local IPv4 UDP 5353 and returns `parse_ndi_sources` results, behind a switch OFF at start; then a Sources page and persistence. PC test needs coordination with the Media Server and Flashback threads first.

## Storage & Cleanup Report
Disk before/after: 60G available after build, not measured before. Build artifacts removed: none. Remaining oversized directories: NOT RUN (only signalnet built). Skipped: no cleanup, small build.
