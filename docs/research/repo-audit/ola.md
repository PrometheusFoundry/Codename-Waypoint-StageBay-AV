# ola (Open Lighting Architecture)

Owner: GIDEON (repo audit). Date: 2026-12-22. Status: PROPOSED. Docs only.
Upstream: `OpenLightingProject/ola`, audited at `3f870a7` (2026-10-14). Read-only shallow clone; nothing executed.
Depth: structural survey. Labels: **VERIFIED** / **UNVERIFIED**.

## 1. What it is
A C++ daemon (`olad`) and libraries that route DMX between networks and USB interfaces, with RDM (remote device management) support and Python, Java and JavaScript clients.
- Plugins: `artnet`, `e131` (sACN), `usbpro`, `opendmx`, `ftdidmx`, `dmx4linux`, `shownet`, `pathport`, `kinet`, `openpixelcontrol`, `osc`, `spi`, `gpio`, `uartdmx`, `karate`, `renard`, `sandnet`, `stageprofi`, `milinst`, `espnet`, `nanoleaf`, `usbdmx`, among others. **VERIFIED**
- RDM stack in `common/rdm/` (discovery agent, command serialiser, PID store, queueing controller, responder simulations) and an RDM responder test suite in Python. **VERIFIED**

## 2. Licence (split, important)
`LICENCE` says: libola and libolacommon LGPL-2.1+; libolaserver and `olad` GPL-2.0+; Python client LGPL, examples and the RDM Responder Test Suite GPL. **VERIFIED**. Only a separate-process boundary or a clean-room reimplementation keeps StageBay free of GPL. Embedding `olad` is excluded.

## 3. Useful functionality
| Item | Use in StageBay | Department |
|---|---|---|
| USB DMX interface drivers (ENTTEC Pro and others) | The reason to pair with OLA: StageBay has Art-Net and sACN but no USB DMX | Lighting, Playback / Show Control |
| RDM PID definitions and discovery sequence | Reading fixture identity and addresses on a live DMX line | Lighting, Equipment DB |
| Universe patching and merge model | Reference for how several inputs merge to one universe | AV Networking |

## 4. Decision
- **External service.** If a user needs USB DMX, they run OLA (or QLC+ or a hardware node) and StageBay sends Art-Net or sACN to it on the local network. That requires no OLA code in StageBay. **VERIFIED** feasibility: OLA's `artnet` and `e131` plugins exist; StageBay already encodes both.
- **Native, later and optional:** an ENTTEC USB Pro serial writer (a documented, small framing protocol, **UNVERIFIED** here) if on-site experience shows a hardware node is too much to ask. RDM is a larger scope and not recommended natively.
- Do not bundle `olad`.

## 5. Maintenance, security
Maintenance slow (last commit 2026-10-14 in this clone; older release train, autotools build, Windows support described as MinGW only in `README.mingw32`, so Windows reach is weak, **UNVERIFIED** for current state). `olad` serves an HTTP admin UI: keep it bound to localhost.

## 6. Priority
P3 (external, documentation only).
