# Handoff: one cue UI (I MISS CUE + Media Server player), slice U1a

Owner: Claude thread "Merge I MISS CUE and Flashback into one cue UI". Date: 2026-12-23. Status labels as in CLAUDE.md.
Skills used: none invoked as tools (superpowers and verify skills not loaded in this run); verification by cargo only.

## Scope
Parity matrix for one cue screen, then the first build slice: media cues (audio, video, image) in the project cue list.

## Files changed
- `docs/design/cue-ui-convergence-matrix-2026-12-23.md` (new): matrix of cue types, list functions, media properties, servers; slices U1 to U4, I1.
- `crates/showctl/src/media.rs` (new), `cues.rs`, `lib.rs`: `CueKind::Media`, `MediaCue`, `MediaKind`; length from `duration_ms` or from start/end.
- `crates/project-store/src/lib.rs`: migration 39 widens the `cues.kind` check to `media` (rebuild, rows copied).
- `crates/app-dto/src/showcontrol.rs`, `crates/app-core/src/showcontrol.rs`: payload, engine mapping, problems, run length.
- `apps/desktop-ui/src/cue_ui.rs`, `i18n_en.rs`: Audio, Video, Image in the Add row (file path, length), list label and target text.
- `apps/desktop-ui/src/shell.rs`: one-line fix of the build break from PR 276 (`flashback_ui` renamed). Same fix as the UI thread's; drop mine on conflict.

## Decisions
1. One cue list: the project's (`showctl`). The player becomes the engine that plays media cues; its separate list stays until slice U4.
2. Stored as one kind `media` with a JSON payload (no new table).
3. File types follow the player's extension lists (model.js).

## Checks
- `cargo test -p cablepath-showctl -p cablepath-app-dto -p cablepath-project-store -p cablepath-app-core`: pass (VERIFIED), incl. new media tests and store round trip.
- `cargo test -p cablepath-desktop-ui --lib` and `--test i18n`: pass (VERIFIED).
- `cargo clippy -p cablepath-desktop-ui -D warnings`: FAILED on two collapsible-if in `rigging_ui.rs` (not touched here). Other crates clean.
- wasm32 build, Tauri crate, real playback of a media cue from the list: NOT RUN. A media cue fires but nothing hands it to the player yet.

## Known issues
- I MISS CUE show `.json` reader: BLOCKED, no sample file. Format not guessed.
- Starting a media cue does nothing audible yet (no link to the player).
- Add row only; no inspector for volume, loops, output, layer yet.

## Remaining work and exact next step
U1b: in `show_run.rs`, handle `CueKind::Media` in `Fired` like `run_servers`, send to the player through an in-process command (player `pbcmd.js` ops, replica show via `show:replace`), then the inspector tabs. Needs a Windows run.

## Storage & Cleanup Report
- Disk before/after: NOT RUN (cloud container, `df` shows 56G free after builds).
- Build artifacts: `target/` about 3.9 GB, kept (below the 5 GB flag).
- Removed: nothing. Skipped: cargo clean (cache is useful). Recommended: none.


---
# Slice U1b: media cues reach the player, settings block (same owner, same day)

## Files
- `crates/showplayer/host/cue-link.js` (new), `src/web.rs`: playback page takes `{stagebayMedia:{op,id,cue}}` from its parent and plays the cue under id `sb-<id>` (a second start replaces the first; the player's own list is untouched). Only `playback.html` carries it.
- `apps/desktop-ui/media-server-slot.js`: `window.stagebayMedia(msg)`; returns false when the player has not been started (its page is first shown on the Media Server page).
- `apps/desktop-ui/src/{api,show_run,cue_ui}.rs`: fired `Media` cues are sent; PANIC and Rewind send stop all; a clear French/English note when the player is not running.
- `apps/desktop-ui/src/media_cue_ui.rs` (new): settings block (start, end, loops, fades, volume, output, layer, opacity), saved when a field is left; refused values change nothing.
- `crates/showctl/src/media.rs`: `player_cue` maps to the player's property names (seconds).
- `scripts/e2e/player-cue-link.js` (new): Chromium run of the link.

## Checks
- showctl, showplayer, desktop-ui tests incl. i18n: pass (VERIFIED). New: player mapping, settings apply/refuse, web.rs page wiring.
- `scripts/e2e/player-cue-link.js`: 3 of 3 pass in Chromium against the example server (VERIFIED, synthetic audio).
- `cargo check -p cablepath-desktop-ui --target wasm32-unknown-unknown --features tauri`: pass (VERIFIED).
- clippy: fails on `rigging_ui.rs` collapsible-if and `web.rs` line 32 doc comment, both already on main; new code is clean.
- NOT RUN: Windows run in the real app (cue from the Cues page through slot, port, WebView2), video output windows from a list cue, Tauri crate build (no gtk here), macOS.

## Known issues and limits
- The player must have been opened once (Media Server page) in the session; otherwise the Cues page says so.
- Duration of a media cue is typed (or from start/end); it is not read from the file, so a cue without a length does not hold the list timing.
- Image cues stay up until stopped.
- Volume, fades, output follow player fields; not checked against its audio on Windows.

## Next step
Windows run on the PC: Cues page, add a Video cue with a real file, GO, check picture on the output and PANIC. Then U2 (group, fade, start/stop, text, timer).

## Storage & Cleanup Report
- Disk: NOT RUN before/after (cloud). `target/` about 6 GB after wasm and examples: above the 5 GB flag, kept to avoid a rebuild; nothing removed.
- Recommended: delete `target/debug/deps` test executables over 20 MB if the disk fills.
