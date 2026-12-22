# sounddocs (SoundDocs)

Owner: GIDEON audit thread. Date: 2026-12-22. Status: PROPOSED. Docs only.
Upstream: `SoundDocs/sounddocs`, audited at `533451d` (2026-06-15). Read-only shallow clone; nothing run.
Depth: structural survey plus function lists of the calculation modules. Labels: **VERIFIED** / **UNVERIFIED**.

## 1. What it is
A React/Vite/Zustand web app with a Supabase back end (76 SQL migrations, edge functions) for audio and production documents: patch sheets, stage plots, technical riders, run of show and production schedules, LED pixel maps, a comms planner (wireless beltpacks, transceivers, PoE budget), lens and ultra-short-throw projector calculators, audio formulas, and an FFT analyser with a Python capture agent. **VERIFIED** (README and `apps/web/src/pages`).
Calculation modules seen: `ustCalculations.ts`, `lensScoring.ts` (foot-lamberts, lens shift feasibility, zoom position, scoring profiles), `dsp.ts` (EQ filter models for vendor presets), `commsPlannerUtils.ts` (channel table, PoE budget, deployment checklist exports), `mountCompatibility.ts`, `manufacturerNormalization.ts`. **VERIFIED**

## 2. Licence
**AGPL-3.0** (`LICENSE`, README badge). **VERIFIED**. This is the strictest licence of the twelve: it extends to network use. Copying or translating its code into StageBay, or running a modified copy as a service, brings AGPL obligations. **Ideas and public physics only.** Any StageBay implementation must be written from public formulae and specifications and checked by independent golden tests, not derived from this source. Reviewers must not paste from it.

## 3. Useful ideas
| Idea | StageBay approach | Department |
|---|---|---|
| Document set (patch sheet, stage plot, rider, run of show) | StageBay already has run of show (`crates/timing`) and signal flow; add patch sheet and rider as report templates over the shared database | Technical Documentation, Audio |
| Projector lens and throw calculator, foot-lamberts, lens shift | Native pure calculator from public optics (throw ratio, lumens per area); fits Mapping Designer phase 9 | Video |
| Comms planner with PoE budget and deployment checklist | Native: ports, PoE watts per switch and per device are already equipment data | AV Networking, Power |
| Pixel map designer | Already covered by `crates/ledwall`; compare feature list only | LED Walls |
| Stage plot symbol library | Native symbols for the rigging and staging sheets; draw in CADcraft, not in StageBay | Staging / Rigging |
| Analyser agent pattern (local capture agent over WebSocket) | Not adopted; StageBay does not ship an FFT analyser | Audio |

## 4. Decision
**Idea source only, no code reuse.** Do not run it as a companion service. The cloud, share-by-link and Supabase model contradicts the local-first rule (CLAUDE.md "runs locally/offline"), so none of it applies architecturally either.

## 5. Maintenance, security
Active in 2025 to 2026; single Docker/Supabase self-host path. Not relevant to StageBay's attack surface because nothing is adopted.

## 6. Priority
P2 for the ideas (calculators and documents); no integration.
