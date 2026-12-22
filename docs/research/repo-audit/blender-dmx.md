# blender-dmx (BlenderDMX)

Owner: GIDEON audit thread. Date: 2026-12-22. Status: PROPOSED. Docs only.
Upstream: `open-stage/blender-dmx`, audited at `84c7dae` (2026-12-13), add-on 2.3.2, Blender >= 4.2. Read-only shallow clone; nothing executed.
Depth: structural survey. Labels: **VERIFIED** / **UNVERIFIED**.

## 1. What it is
A Blender add-on that visualises DMX lighting: GDTF fixtures in a 3D scene, MVR import and export, live control by Art-Net, sACN, OSC, PSN (tracking), plus a recorder/sequencer and MVR-xchange networking.
- ~15,300 lines of Python in the top-level modules (`gdtf.py`, `fixture.py`, `dmx.py`, `artnet.py`, `network.py`, `mvr.py`, `in_out_mvr.py`, `mvrxchange/`, `panels/`). **VERIFIED**
- Protocol modules: `artnet.py` (ArtPoll and ArtNet handling), `panels/protocols/{artnet,sacn,osc,psn,mvr,live,sinette}.py`. **VERIFIED**
- Vendored wheels: pygdtf 1.4.5, pymvr 1.0.7, sacn 1.9.1, oscpy, ifaddr, open_stage_zeroconf, pypsn, io_scene_3ds, websocket_client, sinette. **VERIFIED** (`blender_manifest.toml`, `DEPENDENCIES.md`)

## 2. Licence
GPL-3.0-or-later (`LICENSE`, manifest `SPDX:GPL-3.0-or-later`). **VERIFIED**. Copying or linking its code into StageBay would force GPL on the combined work. `ASSETS_ATTRIBUTION.md` exists, so bundled assets carry separate terms (**UNVERIFIED**).

## 3. Useful ideas
| Idea | StageBay use | Department |
|---|---|---|
| Fixture beam, gobo and colour model driven by GDTF channel functions | Reference for how GDTF attributes map to visuals; no code reuse | Lighting |
| MVR in/out and MVR-xchange (TCP, WebSocket, mDNS) | Interoperate: StageBay exports MVR, the visualiser reads it | Lighting, Technical Documentation |
| DMX monitor and universe views | Patch conflict view ideas | AV Networking |
| Recorder panel (capture DMX to timeline) | Idea for cue capture, low priority | Playback / Show Control |

## 4. Decision: external, interchange only
- Keep BlenderDMX as an **external application** (GPLv3, Blender dependency, 3D scope outside StageBay).
- Integration surface is files and wire protocols that StageBay owns anyway: MVR export (see python-mvr) and sACN or Art-Net output from `crates/showctl` (existing `artnet_packet`, `sacn_packet`). **VERIFIED** on the StageBay side (`crates/showctl/src/dmx.rs`).
- Do not embed, link or translate its Python. Reading it to understand behaviour is fine; copying structure line for line is not.
- MVR-xchange is a documented protocol (spec text not read here, **UNVERIFIED**); consider it only after MVR file exchange works.

## 5. Maintenance, security
Active (commits within 10 days of audit), small maintainer group, Discord community. It runs inside Blender and opens network sockets: if a user runs it beside StageBay, StageBay's DMX output stays a switch that is OFF at start (existing posture) so a visualiser never receives unintended output.

## 6. Priority
P3 (only via MVR and DMX output, both of which are built for other reasons).
