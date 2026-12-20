# Software audit: Resolume Arena (and Avenue)

- **Status:** PROPOSED. Docs only. Date 2026-12-20. Author: research thread, group B.
- **Class (spec section 23):** B, external application integration. StageBay controls Resolume and exchanges documents with it; it does not rebuild a VJ engine. A native StageBay media-pool and layout model is category A.
- **Prior draft:** `/mnt/project-files/research-drafts-2026-12-20/resolume.md`. Reused and re-verified. Pages the draft knew only from the support index are still labelled Not yet verified here unless I read them.
- **Feature rows:** `docs/research/feature-matrix/resolume.csv` (28 rows).
- **Open decision (not mine):** whether StageBay builds a media server at all (`docs/roadmap/master-spec-2026-12-20.md`). This audit supports "control it, do not rebuild it".

## Verification labels
Documentation verified = read on `resolume.com/support/en/...` this session. Not yet verified = only the support index description, or memory. Source-code verified, Behaviour observed, Hands-on tested: **none** (closed source, no licence, no GPU, no display in this container). The Resolume example code on GitHub was not cloned.

## 1. Sources actually read
| Page | Version shown | Read |
|---|---|---|
| Support index `resolume.com/support/en/` | n/a | page list and one-line descriptions |
| `osc` | v7.18 and v6 | full |
| `restapi` | v7.8 | full |
| `websocket-api` | v7.8 | most (action list, setup, parameters) |
| `avenue-arena-difference` | v7 | full |
| `advanced-output` | v6 | full |
| `edge-blending` | v6 | full |
| `preparing-media` | v6 | full |
| `tech-specs` | v7.28.0 and older tabs | minimum and recommended table |
Pages I tried that do not exist at that address (the server returned the index instead): `timecode`, `ableton-link`, `composition-files`, `dxv`, `osc-shortcuts`. The index lists SMPTE, Sync to DJ and Ableton Link under other slugs; they were not read.
Version drift: the pages are marked v6, v7 and v7.18 to v7.28. A feature may differ between those. Always record the version when testing.

## 2. Interface
- Workflow vocabulary from the index: **composition**, **layers**, **clips**, **columns**, **decks**, **groups**. A clip grid with layer rows (support index; the Layers, Clips, Decks and Composition pages were not read).
- Dockable **Interface Layouts** and a **Dashboard** exist (index only).
- **Shortcut edit modes** for keyboard, MIDI, DMX and OSC: enter a mode and click a control to bind it, or in OSC mode to see its address (OSC page, read).
- **Advanced Output** is a separate window with Screens, Input Selection, Input Maps, Output Setup, Output Transformation, Edge Blending, DMX Output and Key Modifiers; screen setups are saved in a preset dropdown (Advanced Output page, read).
- Lesson for StageBay: every control has a stable address, so a UI element, an OSC message and a keyboard shortcut are one concept. Apply that to StageBay's palette, Live Mode and Companion bindings.

## 3. Functional inventory
See the CSV. Highlights verified from pages read:
- Avenue is "our VJ software"; Arena adds **projection mapping, edge blending, SMPTE timecode input, Denon StageLinQ, Pioneer Pro DJ Link, DMX control, DMX fixture output, capture card output, groups and slice transforms** (difference page).
- Both have a fully functional demo with a visual watermark and a periodic robotic voice; Avenue can be upgraded by paying the difference (difference page).
- Advanced Output can drive display outputs, capture cards (for example a Blackmagic Intensity), DMX pixel strips and virtual outputs (Syphon, Spout) (Advanced Output page).
- Edge blending needs at least about 15 percent overlap; per-slice controls Gamma R G B, Power, Luminance, Gamma; Black Level Compensation is on the output tab (Edge Blending page).

## 4. Technical architecture
- **Platforms (Tech Specs v7.28):** Windows 10 minimum, Windows 11 recommended; macOS 13.4 Ventura minimum, macOS 14 recommended; 8 GB RAM minimum, 16 GB recommended; recommended Nvidia RTX 4070 or Apple M2 Max.
- **Engine, language, rendering API:** not stated on the pages read. GPU rendered (the DXV codec is decoded on the GPU, Preparing Media page). Shader format ISF has a page in the index (not read). NOT YET VERIFIED beyond that.
- **Network surfaces:** OSC input default port 7000 with Bonjour/ZeroConf announcement; web server default port 8080 (Wire 8081) on listen address 0.0.0.0 by default, so it listens on every interface unless changed (REST page). StageBay must warn before enabling it on a shared network.
- **Codecs:** DXV is the recommended GPU codec; keep audio in separate uncompressed PCM files; do not install codec packs (Preparing Media page).

## 5. Algorithms
Not published. Observable behaviour and documented parameters only:
- Edge blend: gradual fade of the overlap with gamma and power curves plus black-level compensation. StageBay's Mapping Designer needs its own, independently validated blend maths (see the MadMapper audit for the same problem). A golden test can use a synthetic two-projector overlap.
- OSC float mapping: a float 0.0 to 1.0 maps linearly onto the parameter's range, for example scale 0.0 to 1.0 equals 0 to 1000 percent so 0.1 is 100 percent (OSC page). An Int address accepts a float and maps it linearly across its range.
- Blend modes: 51 modes numbered 0 to 50, selectable by number or by name string (OSC page).

## 6. File formats
- **Compositions and decks:** the index lists Patch Compatibility ("which version your patch needs") but the composition file format was not read or examined. Do not assume XML, JSON or any structure.
- **Advanced Output presets and OSC shortcut presets are plain `.xml` files** in the Resolume documents folder (the output presets in `Resolume Avenue-Arena 5/presets/screensetup/` on the v6 page; folder name may differ in newer versions) and can be copied between Mac and PC (Advanced Output page, OSC page). Schema not examined.
- **REST and WebSocket payloads are JSON** (WebSocket page).

## 7. Integration and API
| Interface | Facts (Documentation verified) | StageBay use |
|---|---|---|
| OSC in | Fixed addresses such as `/composition/layers/1/video/opacity`, `/composition/layers/2/clips/8/transport/position`, `/composition/selectedlayer/...` relative addressing; types float, int, colour (`r`), string; absolute value with `"a"`; relative with `"+" "-" "*"` | Primary live control from Show Control |
| OSC out | Optional; presets decide what is sent; wildcards for all layers or clips; custom address redirects a value to another app; polling | Confidence feedback for Live Mode |
| REST API | HTTP, enable in Preferences > Web Server, reference served by the app for your version | Structure changes, thumbnails, effect and source lists |
| WebSocket API | `ws://address:port/api/v1`, JSON, actions subscribe, unsubscribe, set, get, reset, trigger; on connect it sends the composition, all sources and all effects | Continuous state mirror |
| MIDI, keyboard, DMX shortcuts | Exist (index) | Via Companion or direct, later |
| SMPTE, Ableton Link, DJ sync | Exist; SMPTE, StageLinQ and Pro DJ Link are Arena only | Timing/sync module later |
| MCP servers | Resolume documents MCP servers for natural-language control | **Excluded**: the shipped StageBay app takes no required AI dependency |
Do not invent addresses. The only authoritative list is the reference generated by the running app for the installed version. A real Resolume was not available, so no address was tested.

## 8. Workflows (reconstructed from the pages, not run)
1. Prepare media: convert to DXV with Alley, keep audio separate and uncompressed, place on fast SSD.
2. Build the composition: layers, columns, clips, effects, blend modes.
3. Configure outputs in Advanced Output: screens, slices, input maps, warp, blend; save a preset per venue.
4. Control: OSC, REST, MIDI or lighting desk; watch OSC output for feedback.
5. Perform; record or stream.
For StageBay: step 3 is the part that overlaps with StageBay's venue and LED wall data. Preset XML import is the interoperability candidate once a real file is inspected.

## 9. What it does poorly (opportunities)
Observations from the documentation, not from use.
- Projection mapping, edge blending, SMPTE and DMX control sit in the more expensive tier, so a small venue cannot try them.
- Output setups are stored as presets tied to a computer's displays, not to a venue record that also holds screens, cable runs and projector data.
- The OSC address list changes with the composition ("the list of addresses changes depending on how you have your composition set up"), so a control surface cannot be generated without the running app.
- The web server defaults to all interfaces.
- Media preparation (DXV, separate audio) is manual advice, not a checked step; StageBay's asset register and pre-show check can verify it.

## 10. Licensing and legal
Proprietary, Resolume BV. Demo is full-featured with watermark. EULA text was not read. Publicly documented APIs (OSC, REST, WebSocket) may be used for interoperability; no reverse engineering, licence bypass or copying of the DXV codec or the app's assets is proposed. DXV and Alley are separate downloads with their own terms (not read). Sample pages were paraphrased with short quotes only.

## 11. Verification summary
| Claim | Label |
|---|---|
| OSC addressing, types, ports, wildcards | Documentation verified |
| REST and WebSocket existence, ports, action list | Documentation verified |
| Avenue vs Arena feature split | Documentation verified |
| Edge blending parameters and overlap guidance | Documentation verified |
| Advanced Output presets are XML | Documentation verified (v6 page) |
| Composition file format, ISF details, Wire, Alley behaviour, SMPTE and Link pages | Not yet verified |
| Anything that needs a running Resolume | Not yet verified: no Resolume in this environment |

## 12. Next steps (proposals)
1. On a PC with the free demo, record one real `GET /composition` and one WebSocket session and store them as fixtures.
2. Inspect one real screen-setup preset XML (sanitised) to decide on an import for the Mapping Designer.
3. Read the Output Transformation, Input Selection and Screens pages before any geometry work.
