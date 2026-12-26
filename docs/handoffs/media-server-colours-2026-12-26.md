# Handoff: right colours for transparent and small films in the Media Server

Owner: Claude, Media Server integration work. Date: 2026-12-26. Status labels as in CLAUDE.md.
Skills used: `verify` guidance.

## Scope
Colour faults found when all media formats were run in the StageBay window on Windows, and the results of that run.

## Files changed
- `crates/showplayer/src/media.rs`: the FFmpeg filters and the colour matrix read from the film.
- `crates/showplayer/web/mediatools.js`: hands the matrix and the width to the conversion.
- `scripts/e2e/player-formats.js`: 3 colour cases, and `PART` and `PORT` to run it in parts (about 80 s instead of 4 minutes).
- `docs/media-formats.md`.

## What was wrong and is fixed
- Premultiplied transparent films, kept transparent, came out at half brightness. Newer FFmpeg versions take a picture that carries its
  own alpha for straight already, so `unpremultiply=inplace=1` changed nothing. Colour and alpha are now split first, which works in both.
- Films less than 720 lines high were always read as BT.601, even when tagged BT.709 or when they were a wide LED strip: green 0,200,0
  came out as 16,235,7. The film's own tag now counts.
- Small films were marked with SMPTE 170M primaries, which a colour managed screen shifts. They are now marked BT.709. That this explains
  the small shift seen on Windows (125,18,0 instead of 128,0,0) is an inference: UNVERIFIED until it is run there.

## Checks
- Windows, before this change, build of main 6027ee7: 161 cases, 156 play, 3 wrong colours, 2 not made (VERIFIED on one computer).
- `player-formats.js` on Linux: 163 play with FFmpeg 6.1, 161 play with a build of 2026-12-25; the files that FFmpeg cannot make are
  skipped (VERIFIED). The two colour faults were first seen to fail there, then to pass.
- 69 crate tests, `player-functions.js` 32 of 32, `player-cue-link.js`, `player-browser.js` pass (VERIFIED, Linux).
- Windows with this change: NOT RUN. macOS: NOT RUN.

## Known issues
- Copies converted before this change keep their wrong colours. Delete them from `StageBay Converted` and add the film again.
- The slow memory growth on Windows is still open. The run of 2026-12-25 ended after about 5 minutes, because the test app was gone;
  cause UNKNOWN.

## Storage & Cleanup Report
- Disk space before session: 31 GB free. After session: 31 GB free. Storage recovered: only test media.
- Build artifacts removed: none.
- Remaining oversized directories: `target`, about 25 GB, in a temporary cloud container (over the 5 GB and 10 GB flags).
- Cleanup intentionally skipped: `target`, in use for the next builds.
- Recommended maintenance: none for the repository.

## Next step
Run the transparent and colour cases on Windows with this change, then the 2-hour memory run.
