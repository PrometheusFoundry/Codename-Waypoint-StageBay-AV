# Handoff: every kind of media file in the Media Server

Owner: Claude, Media Server integration work. Date: 2026-12-24. Status labels as in CLAUDE.md.
Skills used: superpowers guidance and `verify`.

## Scope
Which video, sound and picture files the Media Server takes, plays or converts. The table is `docs/media-formats.md`.

## Files changed
- `crates/showplayer/src/media.rs`, `src/host.rs`, `web/mediatools.js`, `web/model.js`; `crates/showctl/src/media.rs` (same list of endings).
- `scripts/e2e/player-formats.js` (new): makes 160 files, adds, converts, fires and checks each one. Run it with a part of a name for a few.

## What was wrong and is fixed
- 13 kinds of files FFmpeg can read were refused by their ending (VOB, M2T, DV, ASF, DIVX and others).
- Raw DV claims 60000 pictures a second, and the conversion tried to make them: it never ended and blocked all later ones.
- Sound above 96 kHz in a film stopped the conversion. Anamorphic 1440x1080 became 1918 pixels wide.
- Premultiplied transparency was treated as straight: dark edges when kept, too dark when flattened.
- HDR that only the container names could not be converted.
- An MP4 with only sound became a video cue. The second sound track of a film could not be chosen. TIFF and similar were refused.

## Checks
- `player-formats.js`: 160 play, 0 do not; CAF with AAC skipped (VERIFIED, Linux, Chromium).
- `player-functions.js` 32 of 32, `player-browser.js` PASS, 68 crate tests pass, 4 of them new today (VERIFIED, Linux).
- Conversion of an 8K HDR film of 30 seconds on Windows (previous change): 34 s, Intel hardware encoder, 3840x2024 SDR, FFmpeg at
  about 3.5 GB (few readings), 0 of 642 frames dropped (VERIFIED on one computer).
- Windows for this change: NOT RUN. macOS: NOT RUN. Files from real cameras and editing programs: NOT RUN.

## Known issues
- The preflight check, the duration of a conversion and the disk space it takes are as before: a long ProRes film takes minutes.

## Storage & Cleanup Report
- Disk space before session: 32 GB free. After session: about the same. Storage recovered: only test media.
- Build artifacts removed: none.
- Remaining oversized directories: `target`, about 25 GB, in a temporary cloud container.
- Cleanup intentionally skipped: `target`, in use for the next builds.
- Recommended maintenance: none for the repository.

## Next step
Run `player-formats.js`, or the same files by hand, on Windows. Then decide on image sequences.
