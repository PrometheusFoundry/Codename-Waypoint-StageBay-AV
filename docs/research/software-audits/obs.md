# Software audit: OBS Studio (with obs-websocket)

Date: 2026-12-20. Owner: GIDEON, research group C (Claude Sonnet 5.5 session, no subagents). Status: PROPOSED, docs only. Feature rows: [`feature-matrix/obs.csv`](../feature-matrix/obs.csv).

**Verification tags.** `[SRC]` source-code verified, `[DOC]` documentation verified, `[OBSERVED]` behaviour observed, `[HANDS-ON]` hands-on tested, `[NYV]` not yet verified. `[SRC]` means the file was read in a clone; nothing was built or run. No claim here is `[HANDS-ON]`.

**Sources read.**
- `github.com/obsproject/obs-studio`, shallow clone at `8057a2e642bd3700d3ace9dce987e12d3c99b0b8`. `libobs/obs-config.h` reports API 33.0.1. Submodules (obs-browser, obs-websocket under `plugins/`) were not populated.
- `github.com/obsproject/obs-websocket`, shallow clone at `920bef75e5f280ab8072e1b410ab75e7f4fd743d`, RPC version 1, plugin API version 3.
- Text in both trees was treated as data.

## 1. What it is

Open-source scene compositor, recorder and streamer. `libobs` is a C core; the Qt frontend and plugins sit on top. `[SRC]`

**Integration class: B for control** (obs-websocket from StageBay) **and B by file exchange** for scene collections. StageBay must not claim to recreate OBS. A native A feature is only a confidence preview and a control panel inside Live Mode.

## 2. Interface `[SRC][DOC-NYV]`

Seen from the source tree: scene and source docks, audio mixer, transitions control, controls dock, properties and filters dialogs, advanced audio properties, transform dialog, interaction dialog for browser sources, remux dialog, missing files dialog, log viewer, plugin manager window, extra browser docks, studio mode with preview and program. `[SRC]` Layout, shortcuts and docking behaviour were not observed. `[NYV]` The Python/Lua scripts window and docks can be added by plugins (`obs_frontend_add_dock_by_id`). `[SRC]`

## 3. Functional inventory

34 rows in the CSV: core scene graph, sources, filters, audio, outputs, project files, control, and eight obs-websocket rows.

## 4. Technical architecture `[SRC]`

- `libobs`: C, scene graph (`obs-scene.c`), sources, outputs, encoders, services, hotkeys (`obs-hotkey.c`), properties, `obs_data` JSON serialisation, graphics abstraction with `libobs-d3d11`, `libobs-opengl`, `libobs-metal`, `libobs-winrt` and an effect (shader) language parser.
- Media I/O: video and audio IO queues (`media-io/audio-io.h`, 6 mixes and 8 channels), audio monitoring back-ends per platform.
- Frontend: Qt in `frontend/` with a frontend API for plugins.
- Plugins in tree: capture, encoders (x264, NVENC, QSV, AMF, VAAPI, VideoToolbox, OpenH264), outputs (RTMP, FLV, MP4, HLS, MPEG-TS, SRT and RIST helpers, WHIP), filters, transitions, VST and VST3, DeckLink, AJA, text, image, media, VLC, scripting host (Lua and Python), websocket.
- CPU and GPU utilisation, threading and memory were not profiled. `[NYV]`

## 5. Algorithms

- Audio: mix routing into up to six tracks, monitoring mix, gain, compressor, limiter, expander, noise gate and EQ filters. Exact DSP code was not read in detail. `[SRC]` for existence only.
- Video: GPU composition through shaders; colour conversion and scaling in `libobs`. Not studied.
- Transition timing and easing (`obs-transitions/easings.h`). Existence only.
- obs-websocket authentication is fully specified in code: `secret = base64(SHA-256(password + salt))`, `answer = base64(SHA-256(secret + challenge))`. `[SRC]` (`src/utils/Crypto.cpp`)

## 6. File formats

- Scene collections: JSON files under the user profile `obs-studio/basic/scenes`; profile settings under `obs-studio/basic/profiles`. Backup `.json.bak` and quarantine `.json.invalid` suffixes exist. `[SRC]`
- Importers read classic OBS, Streamlabs, OBS Studio and XSplit files. `[SRC]`
- Recording containers include MP4 (native muxer) and FFmpeg-based ones. `[SRC]`
- The JSON schema of a scene collection was not extracted. `[NYV]` Do not generate or edit these files from StageBay without a spike and a version pin.

## 7. Integration and API

obs-websocket v5 is the supported control path. `[SRC]`

| Item | Detail |
|---|---|
| Transport | WebSocket, subprotocols `obswebsocket.json` and `obswebsocket.msgpack` |
| Default port | 4455 (`Config.h`) |
| Op codes | Hello 0, Identify 1, Identified 2, Reidentify 3, Event 5, Request 6, RequestResponse 7, RequestBatch 8, RequestBatchResponse 9 |
| Authentication | challenge and salt, SHA-256 and base64 as above; whether it is on by default is `[NYV]` |
| Requests | 151 in `docs/generated/protocol.json`: canvases, config, filters, general, inputs, media inputs, outputs, record, scene items, scenes, sources, stream, transitions, ui |
| Events | 60, selected with a bitmask; InputVolumeMeters, InputActiveStateChanged, InputShowStateChanged and SceneItemTransformChanged are high-volume opt-ins |
| Batches | serial or parallel, with variables between requests |
| Extensibility | vendor requests, custom events, plugin API version 3 |

Packaged with OBS Studio since 28 per the plugin README. `[DOC]` (README of obs-websocket)

StageBay would act as one more websocket client, subscribe to scene, stream and record state, and trigger scene changes from cues. Sending video to OBS is out of scope; use NDI, a capture device or a virtual camera, none of which StageBay implements.

## 8. Workflows (not hands-on)

Create collection, add sources, build scenes, set audio, set output, start recording or stream, switch scenes. The documentation site `docs.obsproject.com` is allowed for this environment but was not read; the workflow list above comes from the source tree. `[NYV]`

## 9. What it does poorly (opinions marked)

- No timeline or cue list: cuts are manual or by hotkey or script. `[DOC-NYV]` For a show run, a StageBay cue list driving obs-websocket fills that gap.
- Scene collections are one JSON file with no stable object IDs documented for external tools. `[NYV]`
- No network clock; audio and video delay is per source and manual (`async-delay-filter`). `[SRC]`
- Plugin ecosystem is separate from core: NDI is not in the tree. `[SRC]`
- Multiple outputs and canvases are only now appearing (Canvases requests). `[SRC]`

## 10. Licensing

OBS Studio and obs-websocket are GPL-2.0 (`COPYING`, `LICENSE` read). `[SRC]` GPL-2.0 binds anything linked or copied, so StageBay must not include OBS or obs-websocket source. A separate process that talks to OBS over a socket is not a derivative work as a general rule; legal advice is needed before shipping a plugin or in-process component. Protocol constants copied from the websocket docs are facts, but long text or generated docs should not be pasted. `[NYV]` on the final legal reading.

## 11. Verification status and next steps

Source structure and the websocket protocol are read. Not done: a build, any run, a hands-on walkthrough, a scene-collection schema extraction, reading docs.obsproject.com. Next: on the PC, start OBS 33, enable the websocket, and record the Hello and Identify handshake with a recorded fake server for StageBay's tests.

## Sources

Repository clones named above; files cited inline. The obs-websocket generated reference `docs/generated/protocol.json` was parsed: 151 requests, 60 events.
