# Handoff: Media Server conversion of 8K HDR films

Owner: Claude, Media Server integration work. Date: 2026-12-24. Status labels as in CLAUDE.md.
Skills used: superpowers guidance and `verify` (guardrails, then the real converter on a synthetic film).

## Scope
On Windows, a 7680x4048 AV1 10-bit HDR film without sound could not be converted. The message only said that nothing had
been written. The FFmpeg report named the cause: `malloc of size 69153575 failed` in x264.
The HDR to SDR step works in 32-bit float on whole 8K frames, about 370 MB each, with several in memory at once.

## Files changed
- `crates/showplayer/src/media.rs`

## Decisions
- A picture with more pixels than 4096x2304 is made smaller first (after deinterlacing), so the other steps work on
  the smaller picture. 8K becomes exactly 4K. Wide LED content such as 7680x1080 has fewer pixels and keeps its size.
- Reason beyond memory: common hardware does not decode H.264 above 4096 pixels wide, so an 8K copy would stutter in a show.
- The operator reads that the copy is smaller than the original. The original file is never changed.
- When FFmpeg runs out of memory, the message says so and what to do.

## Checks
- `cargo test --lib` in `crates/showplayer`: 66 pass, 2 of them new (VERIFIED, Linux).
- Same filter chain on a synthetic 7680x4320 HDR AV1 film of one second, 4 cores: peak memory 7499 MB before, 3049 MB after;
  time 22 s before, 6 s after (VERIFIED, Linux). Longer films and more cores NOT RUN.
- The converter itself on that film, on the same film turned to portrait, and with "make lighter": 3840x2160, 2160x3840 and
  1920x1080, all SDR (VERIFIED, Linux).
- Windows: NOT RUN for this change.

## Memory of the running player on Windows
- Main at 20bc2ab, output open, plug-in cue looping: no growth in five states of 3 to 4 minutes (preview on, preview off,
  covered, minimised, plug-in helper restarted) and none in 27 minutes with the preview on (VERIFIED for these runs).
- One earlier 41-minute run of an older build grew by about 22 MB a minute. A debugger was attached to its pages. Cause UNKNOWN.
- A 75-minute run without a debugger is NOT finished.

## Known issues
- An unconverted 8K AV1 film plays without hardware decoding on some computers and may stutter. The player warns about it.

## Storage & Cleanup Report
- Disk space before session: 32 GB free. After session: 32 GB free. Storage recovered: only synthetic films of this test.
- Build artifacts removed: none.
- Remaining oversized directories: `target`, 25 GB, in a temporary cloud container.
- Cleanup intentionally skipped: `target`, because it is in use for the next test builds.
- Recommended maintenance: none for the repository.

## Next step
Convert a synthetic 8K HDR film of at least 30 seconds on Windows with this build and read FFmpeg's peak memory.
