# gstreamer

Owner: GIDEON audit thread. Date: 2026-12-22. Status: PROPOSED. Docs only.
Upstream: `GStreamer/gstreamer` (monorepo), audited at `1903ec6` (2026-12-22), core version 1.29.2.1 (development series). Read-only shallow clone (280 MB); nothing built or run.
Depth: top-level and plugin-directory survey only. The monorepo is too large to read in full; **UNVERIFIED** for anything not listed. Labels: **VERIFIED** / **UNVERIFIED**.

## 1. What it is
A multimedia pipeline framework in C with language bindings. Subprojects include `gstreamer`, `gst-plugins-base`, `-good`, `-bad`, `-ugly`, `gst-libav`, `gst-rtsp-server`, `gst-editing-services`, `gst-python`, `gstreamer-sharp`, and a wrap for `gst-plugins-rs` (the Rust plugin set lives in a separate GitLab repo, not in this clone). **VERIFIED**
Relevant plugin directories seen: `decklink`, `aja`, `srt`, `srtp`, `webrtc`, `dash`, `hls`, `rtsp`, `rtp`, `udp`, `timecode`, `mpegtsmux`, `smpte`, `videomixer`, `audiomixmatrix`, `level`, `spectrum`, `shm`, `inter`, `v4l2codecs`, `nvcodec`, `wasapi`, `directshow`. **VERIFIED** (directory names). NDI is not in this tree (**VERIFIED** absent; availability elsewhere **UNVERIFIED**).

## 2. Licence
LGPL-2.1 for the core and most plugins (`LICENSE` is LGPL-2.1, `gst-plugins-ugly` README warns about patent and licence care). **VERIFIED**. Dynamic linking and use as a separate process are compatible with a permissive StageBay; modifying GStreamer itself triggers LGPL obligations. Codecs (x264, x265 and others) have their own, sometimes GPL, terms: **UNVERIFIED** per codec.

## 3. Fit with StageBay
StageBay's Media Server module already embeds Flashback with an FFmpeg-based engine (`crates/showplayer`, ADR-0012). Replacing it with GStreamer would be a rewrite of a working path, which the project rules forbid without a documented reason.
| Candidate use | Verdict | Department |
|---|---|---|
| Ingest SRT, RTSP or HLS streams for monitoring | External: `gst-launch-1.0` or a user-run tool; StageBay shows status only | Video, AV Networking |
| DeckLink or AJA output | Out of scope; vendor SDK terms, not read | Video |
| Timecode, SMPTE test patterns | Re-implement the maths natively if needed (`crates/timing`) | Playback / Show Control |
| Audio level and spectrum | Native (`crates/audio` territory) if ever needed | Audio |

## 4. Decision
**Do not integrate.** Keep as an optional external tool. Revisit only if a concrete requirement for SRT or RTSP ingest appears; then evaluate Rust bindings (`gstreamer-rs`, licence **UNVERIFIED**) behind an adapter and a feature flag. Never ship GStreamer plugins in the base installer.

## 5. Maintenance, security
Extremely active; frequent security advisories (`security-advisories/` directory exists, **VERIFIED**). Large attack surface in demuxers. Bundling would add an update duty for StageBay.

## 6. Priority
P4 (parked).
