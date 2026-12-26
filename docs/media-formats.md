# Media files in the Media Server

What happens when a file is added. "Plays" means the file itself is played. "Converts" means FFmpeg makes a copy in the folder
`StageBay Converted` beside the original, by itself, and the cue then uses the copy. The original file is never changed.
Every line without a remark was made with FFmpeg, added, fired, and seen moving and heard in Chromium on Linux by
`scripts/e2e/player-formats.js` (163 files, 2026-12-26).
In the StageBay window on Windows (2026-12-25, 161 files, one computer): 156 played, HEVC played directly, 2 could not be made by that
FFmpeg, and 3 films with kept transparency had wrong colours. Colours again on 2026-12-26: right, except the 2 premultiplied films with
kept transparency. Their fix (`media-server-premultiplied-2026-12-26.md` in the handoffs) in that window: NOT RUN.

## Video

| Codec | Containers tested | Result |
|---|---|---|
| H.264 8-bit 4:2:0 | mp4, m4v, f4v, 3g2 | Plays |
| H.264 in other containers, or with PCM, AC-3 or DTS sound | mov, mkv, avi, ts, mts, flv, raw | Converts, picture copied without loss where possible |
| H.264 10-bit, 4:2:2, 4:4:4 | mov, mp4 | Converts |
| H.265 (HEVC) | mp4, mov, mkv, raw | Plays where the computer has a hardware decoder, else converts |
| VP8, VP9, AV1 | webm, mp4 | Plays. AV1 in ivf converts |
| ProRes 422 Proxy, LT, 422, HQ | mov, mxf | Converts |
| ProRes 4444, 4444 XQ | mov | Converts, with or without transparency |
| HAP, HAP Alpha, HAP Q | mov | Converts |
| DNxHD, DNxHR | mov, mxf | Converts |
| Photo-JPEG, Motion JPEG | mov, avi | Converts |
| MPEG-1, MPEG-2, MPEG-4 (DivX, Xvid) | mov, mp4, mpg, vob, m2v, m2ts, m2t, avi, mxf (XDCAM), gxf | Converts |
| H.263 | mov, 3gp | Converts |
| DV, DVCPRO, DVCPRO50, NTSC and PAL | mov, avi, dv | Converts |
| CineForm, Animation, PNG, v210, Cinepak, Sorenson | mov | Converts |
| Uncompressed RGB, HuffYUV, Ut Video, FFV1, JPEG 2000 | avi, mkv, nut, mxf, y4m | Converts |
| WMV, Flash, Theora, RealVideo | wmv, asf, flv, ogv, rm | Converts |

- HDR (PQ and HLG) becomes SDR. Interlaced film is deinterlaced. A variable frame rate becomes constant.
- More pixels than 4096x2304 becomes smaller (8K becomes 4K). Wide strips such as 7680x1080 keep their size.
- Transparency: the player asks to keep it (a VP9 WebM copy) or to flatten it on black. Premultiplied and straight files are told
  apart by their colours. A film that has only dark half-transparent parts gives no proof and is read as straight.
- Colours: a film tagged BT.709 or BT.601 keeps that setting. Without a tag, up to 576 lines high and less than 1280 wide counts as
  BT.601, the rest (a wide LED strip too) as BT.709.
- Several sound tracks: Media Tools (Ctrl+M) has a menu for the one that plays. Eight mono tracks: the first two become stereo.

## Sound

| Format | Result |
|---|---|
| WAV 8, 16, 24, 32-bit, float; 8 to 192 kHz; 1 to 16 channels; RF64 | Plays |
| WAV 64-bit float, ADPCM, mu-law; Wave64 | Converts to WAV |
| AIFF, AIF, AIFC | Converts to WAV |
| CAF with PCM or Apple Lossless | Converts to WAV |
| CAF with AAC | UNVERIFIED: FFmpeg reads it but cannot make a test file |
| AAC, M4A, M4B; MP4 with only sound | Plays. An MP4 or MOV with only sound becomes a sound cue |
| M4A with Apple Lossless, MOV with only PCM sound | Converts to WAV |
| MP3, FLAC, OGG, Opus, MKA, WebM sound | Plays |
| MP2, WMA, AC-3, E-AC-3, DTS, WavPack, TTA, AU | Converts to WAV |

A cue plays two channels. Separate routing of the channels of a 5.1 or 8-channel file is not possible today.

## Still pictures

PNG, JPG, GIF, WebP, BMP, SVG and AVIF play. TIFF, TGA, JPEG 2000, DPX and EXR convert to PNG. PSD and HEIC take the same way:
UNVERIFIED, no test file.

## Not supported

- Image sequences (a folder of numbered pictures as one film).
- Camera raw: Blackmagic RAW, RED R3D, ARRIRAW, Canon Raw.
- NotchLC, and the transparency of HEVC files from a Mac.
- Copy-protected files. PDF.
- ProRes and HAP are not played directly: they need the time and disk space of a conversion first.
