# qlcplus (Q Light Controller Plus)

Owner: GIDEON audit thread. Date: 2026-12-22. Status: PROPOSED. Docs only.
Upstream: `mcallegari/qlcplus`, audited at `44ee41c` (2026-12-21), version 4.14.4 per `CMakeLists.txt`. Read-only shallow clone; nothing executed.
Depth: structural survey plus targeted greps (fixture XML, engine file list, plugin list). Labels: **VERIFIED** / **UNVERIFIED**.

## 1. What it is
A C++/Qt (5 or 6) lighting controller: fixture library, scenes, chasers, EFX (pan/tilt movement), RGB matrix, shows, virtual console, DMX output plugins.
- Engine: ~1,050 source files overall; `engine/src` holds `fixture`, `universe`, `scene`, `chaser`, `cuestack`, `efx`, `rgbmatrix`, `rgbscript`, `show`, `showrunner`, `grandmaster`, `qlcfixturedef`, `qlcchannel`, `qlccapability`, `qlcphysical`. **VERIFIED**
- Output plugins: `artnet`, `E1.31` (sACN), `dmxusb`, `osc`, `midi`, `ola`, `os2l`, `udmx`, `uart`, `spi`, `gpio`, `hid`, `loopback`, among others. **VERIFIED**
- Fixture library: 1,782 `.qxf` definitions across 146 manufacturer folders under `resources/fixtures`, with an XSD (`resources/schemas/fixture.xsd`). **VERIFIED**
- EFX algorithms present in code: Circle, Eight, Line, Line2, Diamond, Square, SquareChoppy, SquareTrue, Leaf, Lissajous. **VERIFIED** (`engine/src/efx.cpp`)

## 2. Licence
**Apache-2.0** (`COPYING`, README line "Licensed under the Apache 2.0 License"). **VERIFIED**. The coordinator brief assumed GPL; it is not. Apache-2.0 allows reuse and port with notice and a NOTICE carry-over, and is compatible with a permissive or proprietary StageBay. Fixture definition files carry per-author credit in the XML (`<Author>`); whether each author licensed their file under Apache-2.0 is **UNVERIFIED**, so the library should not be bulk copied into StageBay's installer without a licence check. Qt itself is LGPL/GPL/commercial and is not relevant unless StageBay links QLC+ code.

## 3. Useful functionality
| Item | Use in StageBay | Department |
|---|---|---|
| `.qxf` fixture format: channels, presets, capabilities, physical (weight, power, lens, DMX connector) | Second fixture import path beside GDTF; many fixtures exist only here | Equipment DB, Lighting |
| Universe merge rules (HTP/LTP) and grand master | Model for `showctl` channel output when two cues touch one channel | Playback / Show Control |
| EFX math (parametric curves) | Re-implement the shapes natively for pan/tilt effects | Lighting |
| Show/timeline model, chaser step model | Cross-check of the StageBay cue model, not a replacement | Playback / Show Control |
| Fixture remapper (`fixtureremapper`) | Idea for patch migration when swapping a fixture type | Lighting |

## 4. Decision
- **Native adapter, not embedding.** Read `.qxf` into the same equipment records GDTF fills (`crates/qxf`, small: XML in, struct out). The Rust parser needs no Qt.
- **External application** for full lighting programming (virtual console, 3D, Qt UI). StageBay does not rebuild a console; it already has `showctl` (cues, patch, Art-Net, sACN).
- Optional later: QLC+ web remote or its documented control surfaces as a control target. Not read here (**UNVERIFIED**).

## 5. Maintenance, security
Very active (commit the day before the audit); 4.x line, Qt5 and Qt6 both supported by CMake. Largest risk for adoption is per-file fixture provenance, not code quality. XML import needs entity and size limits.

## 6. Priority
P2 (after GDTF). Preserve existing Show Control and patch behaviour.
