# obs-studio

Owner: GIDEON audit thread. Date: 2026-12-22. Status: PROPOSED. Docs only.
Upstream: `obsproject/obs-studio`, audited at `8057a2e` (2026-12-18). Read-only shallow clone (no submodules); nothing built or run.
Depth: structural survey. An earlier product-level audit exists: `docs/research/software-audits/obs.md`. Labels: **VERIFIED** / **UNVERIFIED**.

## 1. What it is
C/C++ (Qt) live production application: scenes, sources, filters, encoders, recording, streaming. Layout: `libobs` (core, plus `libobs-d3d11`, `-metal`, `-opengl`, `-winrt`), `frontend`, `shared`, and ~45 plugins. Plugins seen: `decklink`, `aja`, `obs-ffmpeg`, `obs-x264`, `obs-nvenc`, `obs-qsv11`, `obs-vst`, `obs-vst3`, `obs-outputs` (RTMP, SRT), `obs-webrtc`, `win-capture`, `win-wasapi`, `linux-pipewire`, `mac-avcapture`, `obs-browser` (submodule), `obs-websocket` (submodule). **VERIFIED**
**The `obs-websocket` and `obs-browser` directories are empty in this clone** because they are git submodules (`.gitmodules` points to `obsproject/obs-websocket` and `obsproject/obs-browser`). The WebSocket protocol was therefore not read from source here: **UNVERIFIED** from this clone. The protocol (v5, default port 4455) is covered by documentation in the earlier audit.

## 2. Licence
GPL-2.0 (`COPYING`). **VERIFIED**. No StageBay code may link or include OBS code. A separate process talking over WebSocket is fine. Plugins written against `libobs` are derivative of GPL and are out.

## 3. Useful functionality
| Item | Use in StageBay | Department |
|---|---|---|
| obs-websocket v5 requests and events (scene switch, record, stream, status) | Control OBS from StageBay cues and show an operator confidence panel | Video, Playback / Show Control |
| Scene collection JSON | Do not generate (schema not extracted); at most name scenes the user types | Technical Documentation |
| Stream-service list (`rtmp-services`) | Reference for names only | Video |

## 4. Decision
**External application, controlled over WebSocket.** Native work is a small `integration` target profile (documented requests only, per the integration framework rules in `integration-strategy.md`), tested against a fake server. Writes stay OFF until the user enables them per target. StageBay must not claim OBS function it only triggers.
Not adopted: any capture, encode or compositing code.

## 5. Maintenance, security
Very active, large contributor base, strict release process (`CONTRIBUTING.md`, `SECURITY.md`). The WebSocket password and bind address are the user's: StageBay stores credentials only in the OS credential store if at all, never in a show file or exported settings.

## 6. Priority
P3 (Phase 7 of the existing roadmap; unchanged).
