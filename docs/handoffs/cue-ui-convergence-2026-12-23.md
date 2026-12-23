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
