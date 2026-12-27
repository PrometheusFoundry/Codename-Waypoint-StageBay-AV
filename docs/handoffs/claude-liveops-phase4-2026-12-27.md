# Handoff: Live Operations phase 4, speaker remote (ADR-0018)

- Owner: Claude (cloud session). Date: 2026-12-27.
- Scope: a phone or tablet on the local network reads the slide notes and goes
  to the next or previous slide.

## Files changed
- `crates/liveops/src/remote.rs`, `remote.html`: rules and the page (pure).
- `crates/app-core/src/speaker_remote.rs`: the server (std sockets). `uuid`
  (MIT/Apache-2.0, already locked) gives the random code.
- `apps/desktop-tauri`: `remote_start`, `remote_stop`, `remote_sync`.
- `apps/desktop-ui`: switch, address and code on Live Operations; the show
  runner serves the remote, so it keeps working on any page.

## Decisions
- Off at each start and on project change; nothing saved. New code each time.
- The remote can only start slide cues. It never fires other cues and does not
  move NEXT.
- 8-character code in a header; 10 wrong tries shut an address out, 100 shut
  the remote until it is restarted. Presses are POST only.

## Limits
- Plain HTTP: the code and notes can be read by someone capturing the network.
- No QR code. With several network cards only one address is shown.
- Windows Firewall will probably ask to allow it the first time (UNVERIFIED).

## Checks
See the PR. NOT RUN: a real phone over Wi-Fi, Windows, the Live Operations
panel in the running app, a slide reaching a real output.

## Storage & Cleanup Report
- Disk space before session: NOT RUN (not measured at session start).
- Disk space after session: 48 GB free of 252 GB.
- Storage recovered: none in this phase (51 GB removed earlier, see phase 2).
- Build artifacts removed: none.
- Remaining oversized directories: `target`, about 20 GB (over the 10 GB total).
- Cleanup actions intentionally skipped: `cargo clean`, kept until review ends.
- Recommended maintenance: `cargo clean` before the next large build.
