# Handoff: premultiplied transparency with every FFmpeg version

Owner: Claude, Media Server integration work. Date: 2026-12-26. Status labels as in CLAUDE.md.
Follows `media-server-colours-2026-12-26.md` and corrects it. Skills used: `verify` guidance.

## Scope
Transparent ProRes 4444 and HAP Alpha films with premultiplied colour, kept transparent, were still at half brightness on Windows.

## Files changed
- `crates/showplayer/src/media.rs`, `docs/media-formats.md`.

## What was wrong and is fixed
- The previous change split colour and alpha before `unpremultiply`. That worked with FFmpeg 6.1 and a build of 2026-12-25, but not with
  the build of 2026-11-01 used on Windows, which changes nothing unless the picture is marked as premultiplied.
- The conversion now asks FFmpeg whether it knows that mark (`setparams=alpha_mode`) and sets it. Older versions, which refuse the
  mark, get the plain filter, which works there.

## Checks
- Windows, previous build (5494a82), in the StageBay window: tagged and untagged small ProRes 0,200,0, wide LED strip 0,200,0, straight
  ProRes 4444 128,0,0, transparent PNG film 127,0,0, all right. Premultiplied ProRes 4444 and HAP Alpha 64,0,0 instead of 128,0,0: FAILED.
- Windows, FFmpeg alone, build of 2026-11-01: with the mark the ProRes film gives 255,0,0 at alpha 128, without it 127,0,0 (VERIFIED).
- `player-formats.js transparent` on Linux: 6 of 6 with FFmpeg 6.1 and with the build of 2026-12-25 (VERIFIED). 69 crate tests pass.
- This change in the StageBay window on Windows: 6 of 6 transparent films right, premultiplied ProRes 4444 128,0,0 and HAP Alpha
  127,0,0, both freshly converted to VP9 with alpha (VERIFIED on one computer). macOS: NOT RUN.

## Known issues
- Copies converted before this change are used again and stay dark: delete them from `StageBay Converted` and add the film again.
- The slow memory growth on Windows is still open.

## Storage & Cleanup Report
- Disk space before session: 31 GB free. After session: 31 GB free. Storage recovered: only test media.
- Build artifacts removed: none.
- Remaining oversized directories: `target`, about 25 GB, in a temporary cloud container (over the 5 GB and 10 GB flags).
- Cleanup intentionally skipped: `target`, in use for the next builds.
- Recommended maintenance: none for the repository.

## Next step
The 2-hour memory run on Windows.
