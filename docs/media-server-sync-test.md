# Sync test clip (Media Server)

Check 60 fps playback and audio/video sync on every output with a clip you supply.

**Setup (once):** Media Server page, menu **Show > Choose Sync Test Clip…**, pick the file. StageBay checks it with FFprobe (60 fps, 1920 x 1080, audio present, not variable-rate or interlaced), writes a one-cue show `sync-test/Sync test.showplayer` in the player's data folder, and opens it.
**Afterwards:** **Show > Open Sync Test Clip** reopens it in one click. The path is remembered in the player settings; if the file moved, the picker opens again.

Rules:
- The clip is **never committed, copied or shipped**. The show only names its path. The Twitch Sync Test Sequence is a downloaded YouTube video of unknown licence, so keep it local.
- A clip with no audio, no video or no length is refused with the reason; a wrong frame rate or size is a warning, not a silent pass.
- Needs FFmpeg/FFprobe (same lookup as the rest of the player).

Probed on the clip supplied 2026-12-22 (ffprobe, VERIFIED): H.264 High 1920x1080 yuv420p, 60/1 fps constant, 7201 frames, AAC LC 44.1 kHz stereo, 120.09 s, 8.3 MB.
Optional real-file test: `STAGEBAY_SYNC_TEST_CLIP=<file> cargo test -p cablepath-showplayer real_clip`.

NOT RUN: the menu click inside the Tauri app, playback on a projector, sound card, Windows, macOS. The picture/sound alignment of the clip itself was not watched or heard (no one here can).
