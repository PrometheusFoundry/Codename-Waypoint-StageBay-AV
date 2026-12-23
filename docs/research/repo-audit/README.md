# Twelve-repository audit for StageBay integration

Owner: GIDEON (repo audit). Date: 2026-12-22. Status: PROPOSED, AWAITING USER APPROVAL. Docs only: no production code, no `src` change.
Requested by the project owner on 2026-12-22. One file per repository sits beside this index.

## 1. Scope, method and honest limits
- Twelve repositories were cloned shallow (`--depth 1`), read-only, each into its own empty directory outside this repository. Nothing was built, installed or executed. Contents were treated as data; instruction files inside clones (for example `CLAUDE.md` and `AGENTS.md` in companion and gstreamer) were ignored.
- the StageBay media engine is the project owner's own private repository. It was first missed (outside the session's scope), then attached and cloned on his word; it is covered at `2b48716`.
- Depth is a **structural survey**: licence files, manifests, directory and module lists, changelogs, and targeted reads of the pieces that decide integration. It is **not** a line-by-line read of the complete source, which is not feasible for gstreamer, obs-studio, qlcplus and companion (hundreds of thousands of lines). Each file says what was and was not read.
- Labels: **VERIFIED** (seen in the clone or in this repository), **UNVERIFIED** (not seen). Nothing here is Hands-on tested.
- Rules kept: CADcraft stays the drawing environment; no AutoCAD or DWG editing is introduced and the current DWG viewer is untouched. The shipped app stays local and offline, with no runtime dependency on any of these projects.

## 2. Licence matrix (decides everything)
| # | Repository | Audited at | Licence | Consequence |
|---|---|---|---|---|
| 1 | ledwalltool | `58f0cfa` | MIT | Ported already; keep notice |
| 2 | StageBay media engine | `2b48716` | private implementation; distribution review required | Hosted inside StageBay (ADR-0012) |
| 3 | blender-dmx | `84c7dae` | **GPL-3.0+** | External app, interchange by files and DMX only |
| 4 | qlcplus | `44ee41c` | **Apache-2.0** (not GPL) | Reusable with notice; fixture files need per-file check |
| 5 | gstreamer | `1903ec6` | LGPL-2.1 (codecs vary) | Optional external tool; not bundled |
| 6 | obs-studio | `8057a2e` | **GPL-2.0** | Separate process over WebSocket only |
| 7 | ola | `3f870a7` | LGPL-2.1 libs, **GPL-2.0+ `olad`** | External service only |
| 8 | companion | `edc6545` | MIT plus CLA for core contributors | Control target; protocol port allowed |
| 9 | python-gdtf | `5252bcc` | MIT | Port to Rust with notice |
| 10 | python-mvr | `9bbcabc` | MIT | Port to Rust with notice (closes the "MVR licence unfound" item) |
| 11 | audio-draw | `46387a7` | README says MIT, **no LICENSE file** | Ideas only until a file exists |
| 12 | sounddocs | `533451d` | **AGPL-3.0** | Ideas and public physics only; no code, no service |

StageBay's own licence is still an open decision (`docs/research/architecture-analysis.md` section 8). Nothing recommended below depends on its outcome except that no GPL, AGPL or LGPL-modified code enters the build.

## 3. Native versus external
| Repository | Verdict | Class (strategy doc) |
|---|---|---|
| python-gdtf | **Native** Rust adapter (`crates/gdtf`) | A, file interoperability |
| python-mvr | **Native** Rust adapter (`crates/mvr`) | A, file interoperability |
| qlcplus | **Native** `.qxf` reader; **external** for console work | A and B |
| companion | **External**, connected by HTTP, OSC, later satellite protocol | B |
| obs-studio | **External**, obs-websocket v5 | B |
| blender-dmx | **External** visualiser; MVR and DMX out only | B |
| ola | **External** service for USB DMX; optional native ENTTEC writer later | B |
| gstreamer | **Not integrated**; optional external tool | none |
| sounddocs | **Ideas**, re-derived natively from public physics | A (independent algorithms) |
| audio-draw | **Ideas** for the Signal-flow designer | A |
| ledwalltool | **Native**, done | C |
| StageBay media engine | **Native hosting**, in progress | C |

## 4. Existing StageBay functionality to preserve (no change proposed)
CablePath takeoff (DXF, DWG viewer, measured routes, slack rules, exports), imperial-first measurement service, pull sheet import and reconciliation, cable library and stock inventory, archive and backups, unified show file (ADR-0010) and drawings (ADR-0011), `crates/ledwall` calculations and `.ledwall` import, labels, signal flow, timing, `showctl` (cues, patch, Art-Net and sACN encoding, OSC; network outputs OFF at start, local network only), X32/M32 control model in `crates/audio`, and the StageBay Media Server host (ADR-0012). All new work below adds adapters and tables; it rewrites none of these.

## 5. Findings by department
"Source" names the repository file where the finding comes from. Priority is P1 (do first) to P4 (parked).

### Audio
| Opportunity | Source | Approach | Pri |
|---|---|---|---|
| Typed-port patch canvas UX and connector compatibility rules | audio-draw, sounddocs | Native rule table plus UI in the Signal-flow designer | P2 |
| Patch sheet and technical rider as report templates | sounddocs | Native, over the shared database | P2 |
| Audio formulas (delay, SPL, line-level arithmetic) | sounddocs | Native pure functions from public formulae, golden tests | P3 |
| FFT analyser and DSP presets | sounddocs | Not adopted | P4 |
| Console control already exists (X32/M32) | StageBay `crates/audio` | Preserve | n/a |

### Video
| Opportunity | Source | Approach | Pri |
|---|---|---|---|
| OBS scene, record and stream control | obs-studio | External, WebSocket target profile | P3 |
| Projector lens, throw and brightness calculators | sounddocs ideas | Native, Mapping Designer phase | P2 |
| SRT, RTSP or HLS ingest monitoring | gstreamer | External tool only if needed | P4 |
| StageBay Media Server media playback | StageBay media engine | Native hosting, in progress | in flight |

### Lighting
| Opportunity | Source | Approach | Pri |
|---|---|---|---|
| GDTF fixture import (modes, channels, wattage, weight) | python-gdtf | Native port | P1 |
| MVR plot import (fixtures, layers, DMX addresses) | python-mvr | Native port | P1 |
| `.qxf` fixture import | qlcplus | Native reader, provenance check | P2 |
| EFX movement shapes, HTP/LTP merge | qlcplus | Re-implement natively in `showctl` if cues need them | P3 |
| 3D visualisation | blender-dmx | External, via MVR and DMX out | P3 |
| USB DMX and RDM | ola | External service | P3 |

### LED Walls
| Opportunity | Source | Approach | Pri |
|---|---|---|---|
| Finish parity rows (breakout BOM, feeder size, pixel map export, PDF set) | ledwalltool | Native, LED wall work | in flight |
| MVR `VideoScreen` and `Projector` objects feed the LED wall model | python-mvr | Adapter maps into existing `Wall`, never a second model | P2 |
| Pixel map comparison | sounddocs | Feature check only | P4 |

### Staging / Rigging
| Opportunity | Source | Approach | Pri |
|---|---|---|---|
| Truss, support and fixture positions and weights | python-mvr, python-gdtf | Native import into rigging inventory (weights from GDTF) | P2 |
| Stage plot symbols | sounddocs ideas | Native symbols; plot drawing happens in CADcraft | P3 |

### Power Distribution
| Opportunity | Source | Approach | Pri |
|---|---|---|---|
| Fixture wattage per mode from GDTF and `.qxf` | python-gdtf, qlcplus | Feeds the existing circuit and breaker checks | P2 |
| PoE budget per switch and device | sounddocs ideas | Native, with AV Networking | P3 |

### AV Networking
| Opportunity | Source | Approach | Pri |
|---|---|---|---|
| DMX universe and address fill checks from imported patch | python-mvr, python-gdtf | Native check, reuses `showctl` patch | P2 |
| Network and protocol nodes from MVR | python-mvr | Documentation import (IP, protocol) | P3 |
| Comms planner (beltpacks, PoE, channels) | sounddocs ideas | Native | P3 |
| Art-Net and sACN out | StageBay `showctl`, qlcplus and ola as references | Preserve; already native | n/a |

### Playback / Show Control
| Opportunity | Source | Approach | Pri |
|---|---|---|---|
| Companion HTTP and OSC target, later satellite client | companion | External control; native client crate | P1 |
| OBS WebSocket target | obs-studio | External | P3 |
| Cue merge semantics and chaser model cross-check | qlcplus | Compare with `showctl`; no replacement | P3 |
| StageBay Media Server cue list, patch and DMX sender vs StageBay Cues, patch and `showctl` (two of each) | StageBay media engine | One patch and one sender (StageBay's); decision pending, extends an existing open item | open |

### Equipment Database
| Opportunity | Source | Approach | Pri |
|---|---|---|---|
| GDTF and `.qxf` as import sources with source reference per row | python-gdtf, qlcplus | Equipment rows keep the raw parsed values and the file hash (CLAUDE.md "preserve originals") | P1 |
| Device schema (ports as data) | audio-draw ideas | Align with planned port tables, StageBay's own schema | P2 |
| Manufacturer name normalisation | sounddocs ideas | Native mapping table | P3 |

### Technical Documentation
| Opportunity | Source | Approach | Pri |
|---|---|---|---|
| MVR export of the lighting and rigging state | python-mvr | Native, optional, after import | P3 |
| Patch sheet, rider, deployment checklist, channel table exports | sounddocs ideas | Native report templates (PDF, CSV) | P2 |
| OpenAPI description of StageBay's own local control API | companion pattern | Native, only if a local API is added | P4 |

## 6. Prioritised integration roadmap
Gate: nothing starts until the project owner approves this plan. Each item is a small increment with a handoff, fixtures that are synthetic, and no network call at runtime.

1. **P1 GDTF and MVR import** (`crates/gdtf`, `crates/mvr`, staged import with diff, migration for equipment and patch tables). Highest value: one change feeds Lighting, Equipment DB, Power, Rigging, Networking and Documentation. Acceptance: round-trip fixtures built by hand, ZIP and XML hardening tests, units explicit, user-supplied files only. Matches existing roadmap phase 2.
2. **P1 Companion target** (`crates/integration`): HTTP and OSC out, fake server tests, writes OFF until enabled per target, failures shown. Matches roadmap phase 6.
3. **P2 Calculators and documents derived from public physics** (projection throw and brightness, PoE budget, patch sheet and rider templates), each with an independent second computation. No code from sounddocs.
4. **P2 `.qxf` reader**, after a provenance decision on the fixture files; and **MVR VideoScreen to LED wall** mapping.
5. **P2 Signal-flow designer UI** using the port and connector rules (audio-draw as UX reference only).
6. **P3 OBS WebSocket target**, then Companion satellite client, then MVR export.
7. **P3/P4 Optional**: ENTTEC USB writer, GStreamer ingest, EFX shapes. Each needs its own ADR.

## 7. Risks
- Licence mix-ups: QLC+ is Apache-2.0 (permissive), but OBS, Blender DMX, `olad` are GPL and SoundDocs is AGPL. A reviewer must reject any PR that copies from the GPL/AGPL set.
- GDTF Share and fixture-file terms are unread (UNVERIFIED): work with user-supplied files only.
- GDTF and MVR specs change; pin versions and keep golden files.
- Hostile archives: ZIP bombs, XML entity expansion, path traversal.
- Integration safety: no hidden outbound traffic, no default remote bind, credentials never in show files or settings exports.

## 8. Open questions for the project owner
1. Approve the roadmap order above (GDTF and MVR first, then Companion)?
2. Native Rust port of pygdtf and pymvr, or wrap the existing crates.io `gdtf` crate after a licence and coverage check?
3. May StageBay read `.qxf` fixture files from a user-installed QLC+ library (provenance question), or only GDTF?
4. StageBay's own licence (still blocks any GPL link and any decision on bundled QLC+ fixtures).
5. Should StageBay ever ship a USB DMX writer, or always rely on a node or OLA/QLC+?

## 9. Not run
No code was built or run from any clone. No hands-on test of any product. GStreamer, OBS, qlcplus and companion were not read end to end. `obs-websocket` source is a submodule absent from the clone. 
