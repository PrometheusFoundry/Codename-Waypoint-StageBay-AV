# Handoff: sync test clip (claude-synctest, 2026-12-22)

Scope: user-supplied sync test clip for the Media Server (StageBay Media Server host).
Files: `crates/showplayer/src/synctest.rs` (new), `host.rs`, `menu.rs`, `lib.rs`, `docs/media-server-sync-test.md`.
Decision: reading chosen = menu entries under Show that probe a local clip and open a one-cue show naming its path. The Timing crate (run of show) was not touched: it has no media. No video in git or installer.
Checks: `cargo test -p cablepath-showplayer` 45 passed (4 new); real clip probe passed 60 fps / 1080p / AAC (VERIFIED, env-gated test).
NOT RUN: Tauri menu click, playback, Windows/macOS, clippy.
Next: click Show > Choose Sync Test Clip… on the PC build and play it.
