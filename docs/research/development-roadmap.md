# Development roadmap and verification strategy (research-informed)

Owner: GIDEON (research assembly). Date: 2026-12-20. Status: PROPOSED. Docs only.
This refines `docs/roadmap/master-spec-2026-12-20.md` (phases A to J) with what the 17 audits found. It does not replace it, and it does not start development: section 26.9 says development waits until the project owner has reviewed the research and the architecture.

## 1. Ordering rules

1. Preserve and prove the existing core first (section 00.5): nothing existing is rewritten without a documented reason.
2. Shared data before features: equipment and ports, assets and cues land as migrations before any module that needs them.
3. Native before connected: a module must work offline with its own data before any external product is attached.
4. Connect in order of documentation quality and licence safety, not fame.
5. Each phase ends with a usable build, tests, and updated `development status` cells in the CSVs (so the matrix stays the source of traceability).

## 2. Phases

Module order from `docs/design/integration-plan-2026-12-19.md`: Core, Labels, Signal flow, LED wall, Timing/sync, Show playback, Reference.

| Phase | Content | Module | Class | Depends on | Exit evidence | State on main |
|---|---|---|---|---|---|---|
| 0 | Review research; decisions in `architecture-analysis.md` section 8; fix duplicate ADR-0009 | gate | n/a | the project owner | Decisions recorded as ADRs | open |
| 1 | Core proof: authorised DWG and pull sheet, Windows walkthrough on the newest build, macOS by hand, installer notices (acadrust, ledwalltool) | Core | A | samples | Walkthrough shots, tests | partial |
| 2 | Equipment and port model (migration), move `signalflow` onto it, equipment manager basics, rack list report; GDTF import spike on user files | Signal flow | A and file exchange | 1 | Migration tests, golden reports | not started |
| 3 | Signal-flow designer UI, patch and connector rules as data, signal-flow and patch PDFs | Signal flow | A | 2 | Window check, golden PDF | not started |
| 4 | LED wall designer completion: shared equipment tables, UI, cable schedule joined to takeoff (slices 3 to 6 of the LED ADR) | LED wall | C | 2, LED thread | Golden calculations (hand-verified), parity matrix rows DONE | crate on main |
| 5 | Asset register (SHA-256) and cue list: finish `showctl` slices, Live mode on real cues, crash-reopen | Timing/sync, Show playback | A | 2 | Timing tests, soak test, crash-reopen test | branches only |
| 6 | Integration framework crate with fake protocol servers and per-target profiles; first targets: Companion (HTTP, OSC), Flashback bridge (OSC), then QLab OSC | Show playback | B and C | 5 | Loopback tests; real product runs marked NOT RUN until done | not started |
| 7 | Further targets: OBS (WebSocket v5), Resolume (OSC, REST, WebSocket), Mixing Station (REST, read-only first), MadMapper (OSC tasks), TouchDesigner (OSC) | Show playback, Audio, Video and LED | B | 6 | Per-target terms check, recorded-fixture tests | not started |
| 8 | Network plan (IP, VLAN, Dante and AV-over-IP device lists as documentation) | Signal flow | A | 2 | Fixtures | not started |
| 9 | Mapping Designer calculators (throw, blend overlap, homography) | Video and LED | A | 4 | Golden calculations | not started |
| 10 | Timing/sync maths (timecode, MIDI Clock) and hardware control surfaces | Timing/sync | A and B | 5, 6 | Frame-rate golden tests | partial (`timing`) |
| 11 | Collaboration, 3D, optional local AI | Core | A | all | One ADR each | out of scope until decided |

Reference module (searchable resources) stays a docs page, as already agreed.

## 3. Why this order

- **Companion first** among connected products: one documented HTTP and OSC surface lets operators trigger StageBay buttons and reach hundreds of devices without StageBay learning each vendor protocol.
- **Flashback and QLab OSC next**: both have documented cue addresses (Flashback is our own code; QLab's dictionary is public).
- **OBS, Resolume, Mixing Station, MadMapper, TouchDesigner** follow, each after reading its terms.
- **PlaybackPro, Ableton Link, Dante** are last or documentation-only because their control surfaces are unread, GPL-bound or licence-unread.

## 4. Testing and verification strategy

Evidence labels: Source-code verified, Documentation verified, Behaviour observed, Hands-on tested, Not yet verified. A row's label may only be upgraded by a person or session that actually did the work, and the change goes in the same PR as the evidence.

| Layer | What | Needs |
|---|---|---|
| Unit and golden tests | Calculations with hand-worked expected values; every formula verified by a second, independent computation | Nothing external |
| Parser and adapter tests | Synthetic fixtures; user-supplied files only for formats never read | Fixtures |
| Protocol tests | Fake OSC, WebSocket, HTTP and MIDI endpoints; byte-level checks of what StageBay sends | None of the vendor products |
| Persistence tests | Migration upgrade from every released schema; backup and restore | None |
| Soak and crash tests | Cue engine under a fake clock; reopen after kill | None |
| Window and walkthrough checks | UI on Windows (macOS by hand) | A PC run |
| Hands-on product sessions | Run each reference product, record behaviour with screenshots where permitted, upgrade labels to Hands-on tested | Product installed; table below |

Hands-on sessions needed to turn research into evidence (all NOT RUN):

| Product | What would be proved | Availability noted in audits |
|---|---|---|
| Companion | HTTP and OSC button press, feedback | Free, open source |
| OBS Studio | obs-websocket v5 scene switch and record | Free, open source |
| DaVinci Resolve | Layout presets, dual screen, shortcuts | Free edition |
| TouchDesigner | OSC and WebSocket exchange | Non-Commercial tier, capped resolution |
| Resolume | OSC and WebSocket state mirror | Demo with watermark |
| MadMapper | OSC task GO | Free trial with watermark |
| QLab | OSC GO and status | Mac only; demo mode 60 minutes |
| Mixing Station | REST and OSC against a console or offline | Desktop licence; console need not verified |
| Dante Controller | Device list for documentation | Free, needs Dante devices |
| PlaybackPro | Plus X command guide first | Mac only; demo in USB version |
| Ableton Live | MIDI Clock sync | Edition limits not verified |

Traceability: each row in `feature-matrix/*.csv` carries a Development Status. A feature PR updates the relevant rows (and rebuilds the workbook with `scripts/build-research-workbook.py`), so a reviewer can follow feature to code to test.

## 5. Acceptance for the research phase itself

- 17 audits and 17 CSVs present: met on main (472 rows).
- Workbook, architecture, integration strategy, roadmap: this change.
- Not met and needed before development: the project owner's review; hands-on sessions for the products he wants as first targets; unread terms (Dante, vendor EULAs); the external playback integration notes link (owned by the Flashback thread, not found on main).

## 6. Open questions

1. Which product does the project owner want first after Companion: QLab, Resolume or OBS?
2. Does the crew use QLab (Mac) at all, or is Flashback the playback engine? This decides priority of the QLab bridge.
3. StageBay's licence (blocks the Link and `align` decisions).
4. Does the project owner have authorised DWG and pull-sheet samples for phase 1?
