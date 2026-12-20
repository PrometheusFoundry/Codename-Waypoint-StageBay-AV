# Integration strategy and API assessment

Owner: GIDEON (research assembly). Date: 2026-12-20. Status: PROPOSED. Docs only.
Companion files: `architecture-analysis.md`, `development-roadmap.md`, `feature-matrix.xlsx`, `licensing-questions.csv`, audits in `software-audits/`.

Rule from section 23: **do not confuse an external integration with native implementation, and never claim that a third-party application is recreated because StageBay can talk to it.** Every row below says which it is.

## 1. Classification per application

A native, B external (API, protocol or file exchange), C repository (real source from the two mandatory repositories). Counts are rows in `feature-matrix.xlsx` (472 rows, 17 applications; a row counts once under its Class column; one mixed A/C row counts in both).

| Application | Mostly | What StageBay does | Control path (documented) | Gate |
|---|---|---|---|---|
| DaVinci Resolve | Reference only (A for UI ideas) | Adapts layout philosophy: page bar, layout presets, dual screen, per-user prefs. No integration | none | Scripting is Studio-only; EULA unread |
| GearConnect | A | Own equipment and port model and System Designer | none | ToS unread; no data or file format copied |
| QLab | A (cue model) and B (control) | Own cue list; sends OSC to QLab on Mac for crews that use it | OSC on 53000 (UDP and TCP), MSC | QLab is Mac only; real run NOT RUN |
| Resolume Arena | B | Show Control triggers; confidence feedback in Live mode; asset and output records stay in StageBay | OSC, REST, WebSocket | Some features Arena only; dictionary depends on composition |
| Mixing Station | B | Console control and patch comparison through the app's API | REST, WebSocket, OSC (desktop app only) | Needs the user's desktop licence; API open by default |
| PlaybackPro | A (playlist ideas) | Own run list and cue list; bridge pending | Plus X TCP or UDP commands (guide unread) | Mac only; do not invent commands |
| MadMapper | A (geometry calculators) and B (control) | Mapping Designer calculators; OSC task and GO control | OSC with OSC Query, MIDI, Art-Net, sACN | Full OSC dictionary on a host not read |
| TouchDesigner | B | Send and receive OSC, WebSocket, Art-Net, NDI with a user's patch | OSC, MIDI, Web Server DAT | Free tier capped and not for paid work |
| AutoCAD | B (file exchange) | Reads DXF; DWG through a sidecar spike | none at runtime | DWG closed; real AutoCAD DWG untested |
| Vectorworks | B (file exchange) | GDTF and MVR exchange (planned) | none at runtime | MVR repository licence unfound |
| Bitfocus Companion | B | StageBay buttons and feedback through Companion's HTTP and OSC; no Companion code copied | HTTP, OSC, TCP, UDP, Art-Net, REST API | Core MIT plus CLA; modules per licence |
| OBS Studio | B | Scene, record and stream control over obs-websocket v5 | WebSocket (default port 4455) | GPL-2.0: separate process only |
| Dante Controller | B (documentation only) | Network documentation and device-list import; no Dante protocol | Managed API (paid products) | Terms page unread: do not bundle |
| Ableton Live | B (tempo, MIDI) | Sync by MIDI Clock and MTC; Link only after the licence decision | Link, MIDI | Link is GPLv2+ or proprietary |
| Waypoint (own app) | A | Foundation; unchanged | n/a | none |
| LED Wall Tool | C | Ported to `crates/ledwall` (MIT notice kept); parity matrix in `docs/design/ledwalltool-parity-matrix-2026-12-20.md` | files only (`.ledwall` JSON) | Manufacturer data terms unreviewed |
| Flashback Player | C | Hybrid per ADR-0009 (PROPOSED): StageBay owns cues, Flashback plays; OSC bridge to its documented addresses | OSC (UDP and TCP, default 53100) | `UNLICENSED`; FFmpeg build licence unchecked; parity matrix is owned by the Flashback thread |

## 2. Section 26.8 categories

1. **Reused from the mandatory repositories:** ledwalltool logic (done as a port), Flashback's cue vocabulary and OSC dictionary (bridge).
2. **Implemented natively:** equipment, ports, signal flow, documentation, cue list, asset register, mapping calculators, network plan.
3. **Connected through official APIs:** Mixing Station (REST and WebSocket), OBS (obs-websocket), Resolume (REST and WebSocket), Companion (REST), TouchDesigner (Web Server DAT), QLab OSC dictionary.
4. **Connected through OSC, MIDI or network protocols:** QLab, Resolume, MadMapper, Companion, TouchDesigner, Flashback, Mixing Station OSC, MSC to QLab, MIDI Clock to Ableton.
5. **Supported through file interoperability:** DXF (done), DWG (spike), GDTF and MVR (planned), CSV and XLSX (done), `.ledwall` (read-only adapter planned), user-supplied exports from other products.
6. **Independently developed algorithms:** LED port capacity and power (ported, hand-verified), projection geometry (edge blend overlap, homography), timecode frame maths, cable length rules. Where a reference's exact algorithm is not public, StageBay documents observed behaviour and validates its own result with golden tests.

## 3. Protocol and API assessment

Only addresses and endpoints found in vendor documentation or source may be used. Everything else is **Not yet verified**.

| Target | Transport | Documented surface (see audit) | StageBay use | Not documented here |
|---|---|---|---|---|
| QLab | OSC, UDP replies on 53001, TCP SLIP | `/workspace/{id}/...`, `/cue/{number\|playhead\|id}/...`, passcodes | GO, select, status | AppleScript is Mac only |
| Resolume | OSC, REST, WebSocket (`ws://addr:port/api/v1`) | fixed OSC addresses; set, get, trigger | Triggers and state mirror | REST endpoint list is served by the app |
| Mixing Station | REST, WebSocket, OSC | path subscriptions, metering with 30 to 1000 ms interval | Levels and patch compare from real data only | Per-console coverage |
| Companion | HTTP, OSC (12321), TCP, UDP, Art-Net, REST | press button, set custom variable | Operator buttons | Module licences |
| OBS | WebSocket v5 | Hello, Identify, Request, Event op codes | Scene, record, stream | Scene collection JSON schema |
| TouchDesigner | OSC, WebSocket, Art-Net, NDI | In CHOP and DAT, Web Server DAT | Data exchange | `.toe` internals (never parse) |
| MadMapper | OSC, Art-Net, sACN | task GO and by-number or by-name start | GO and task control | Full dictionary (host unread) |
| Flashback | OSC | `/go /stop /cue/<n>/start`, `/showplayer/` prefix, feedback 53101 | Hybrid bridge | Round-trip latency not measured |
| Dante | Managed API (GraphQL) | paid products only | none now | Terms unread |
| Ableton | Link, MIDI Clock, MTC | Link GPLv2+ | tempo from MIDI | OSC server not found |
| PlaybackPro Plus X | TCP or UDP | command list in an unread guide | none until read | all commands |

### Integration framework rules (PROPOSED)

- Transports live in one `integration` boundary crate; the domain never calls a network.
- Default bind is local only. Remote hosts need an allow-list. Writes to external devices are off until a user enables them per target. Settings import never carries bind addresses or write flags (same posture as Flashback's `settingsio`).
- Every send and receive is logged with time, target, address and result. A failed send is shown, never swallowed.
- A fake server per protocol runs in tests; tests never need the vendor product installed.
- A target profile lists only documented addresses and records the product version it was read for.
- Feedback shown to an operator (levels, meters, state) comes only from the real device. No simulated faders or meters.

## 4. File format compatibility report

| Format | Product | Known | Plan |
|---|---|---|---|
| DXF | AutoCAD | Public reference (sections, entities) | Done (read), annotated export done |
| DWG | AutoCAD | Closed binary | Spike through `acadrust`; real AutoCAD sample needed |
| GDTF and MVR | Vectorworks, lighting tools | Public DIN SPECs (ZIP plus XML) | Planned import and export; user-supplied files only |
| `.ledwall` | LED Wall Tool | Pretty JSON without a version field | Read-only adapter; strict key checks |
| `.showplayer` | Flashback | JSON, version 1, tree of cues | Spike on a real show before any import |
| `.qlab5`, `.als`, `.toe/.tox`, MadMapper project, Mixing Station scene, Dante preset, `.drp`, `.vwx`, PlaybackPro runlist | respective apps | Internals not read | No import or export promised; CSV or live protocols instead |
| `.companionconfig` | Companion | JSON, YAML or compressed export | Optional documentation export only; never write Companion's schema |
| OBS scene collection | OBS | JSON, schema not extracted | Do not generate without a spike and a version pin |

Never assume two similarly named formats are compatible.

## 5. Open licensing questions

Full table: `licensing-questions.csv` and the Licensing sheet of `feature-matrix.xlsx`. Highlights:

1. **Ableton Link, GPLv2 or later (or proprietary).** Using its source would bind StageBay; decide StageBay's own licence or contact Ableton. Until then do not copy or link Link.
2. **OBS Studio and obs-websocket, GPL-2.0.** Talk over the WebSocket protocol from a separate process; no OBS source in StageBay; get legal advice before any plugin or in-process component.
3. **TouchDesigner.** Free Non-Commercial tier is capped at 1280x1280 and not for paid work; a paid job needs Commercial or Pro. StageBay ships no TouchDesigner code and tests run without it.
4. **Dante.** Audinate's licensing and redistribution page was not readable; do not bundle or wrap Dante Controller or Virtual Soundcard; link to Audinate's download. Managed API access is tied to paid products.
5. **Companion.** MIT with a contributor agreement for core; each module has its own licence. Prefer protocol use.
6. **Flashback Player.** Own code, `UNLICENSED`; bundled FFmpeg licence unchecked; revisit before distributing to anyone else.
7. **ledwalltool.** MIT with notice kept; manufacturer catalogue terms unreviewed.
8. **MVR and GDTF specification repository.** No licence file found at the expected path.
9. **acadrust (MPL-2.0).** Installer third-party notice still outstanding.
10. **Vendor EULAs not read** for QLab, Resolume, PlaybackPro, MadMapper, AutoCAD, Vectorworks, GearConnect and Resolve.

## 6. Opportunities where StageBay can improve on the references (section 26.7)

These are analysis from the audits, not evidence of defects in any product.

- **One record for cue, device and cable.** QLab, Ableton, Companion, MadMapper, PlaybackPro and ledwalltool keep show data apart from equipment and cabling.
- **Cross-platform show crews.** Several tools are Mac only; StageBay is Windows first with macOS planned.
- **Patch of record.** Console, Dante and routing patches live in the device or its app; StageBay's signal flow can hold the patch of record and compare it with the device.
- **Explainable lengths.** ledwalltool silently fills cable estimates; StageBay records route, slack, loops and stock rule for every length.
- **Media identity by content hash** rather than file path (Flashback gap).
- **Operator safety.** Warn when a control port is open and writable on a shared network.
- **Documentation as a by-product.** Venue, system, cue and cable paperwork generated from the same data, rather than built per tool.
- **Weak spots to avoid copying:** per-machine licences tied to hardware keys, presets tied to a computer's displays, address lists that cannot be generated without the running app.

## 7. Not done

No external product was run, so no integration is Hands-on tested. Protocol behaviour, latency and failure modes are **NOT RUN**.
