# Handoff: Live Operations phase 2, slides (ADR-0018)

- Owner: Claude (cloud session). Date: 2026-12-27.
- Scope: import a folder of slide pictures (PNG or JPG) as `slide` cues with
  speaker notes. No migration: migration 46 already allows the kind.

## Files changed
- `crates/showctl/src/slides.rs` (new, pure): the slide, its checks, natural
  file order, the player image cue. `CueKind::Slide`.
- `crates/app-dto`, `crates/app-core`, `crates/liveops`: payload, problems,
  pre-show checks. Stills and slides are now also in the file-on-disk check.
- `crates/app-core/src/diskcheck.rs` (new): lists the files of a chosen folder.
- `apps/desktop-ui/src/slides_ui.rs` (new): Slides panel and notes field.
- `apps/desktop-tauri`: `ws_slide_folder` command, `slides` folder picker.

## Decisions
- All slides of one output share one player id, so a slide replaces the last.
- Notes are never sent to the player.

## Checks
See the PR description. NOT RUN: wasm and Tauri build, real window, Windows
run, screenshots, the player actually showing a slide.

## Known limits
- PDF and PowerPoint are not read. No thumbnails.
- A control cue (stop, pause) cannot target a slide; "stop all" clears it.
- Importing the same folder twice adds the slides twice.

## Next step
Speaker remote (LAN page, off at every start), then PDF after choosing a
renderer.

## Storage & Cleanup Report
- Disk space before session: NOT RUN (not measured at session start).
- Disk space after session: 53 GB free of 252 GB at the start of the last test run.
- Storage recovered: about 51 GB (`cargo clean` after PR 364, `target` was over the 10 GB limit).
- Build artifacts removed: the whole `target` directory.
- Remaining oversized directories: `target` is rebuilding; measure before the next session ends.
- Cleanup actions intentionally skipped: none.
- Recommended maintenance: build with `CARGO_INCREMENTAL=0` and debug info off.
