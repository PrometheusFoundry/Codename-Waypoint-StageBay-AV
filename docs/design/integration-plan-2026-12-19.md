# Platform module map and integration plan (2026-12-19)

Status: PROPOSED. Nothing below is built yet. Compare, then build in small stacked PRs.

## Sources and licence
| Source | What it is | Licence / rule |
|---|---|---|
| samandrsn/ledwalltool | Swift macOS LED wall planner, v1.3.1 (`Packages/WallKit`: Model, Analysis, Labels, CableLengths, Routing, Catalog, Equipment) | MIT (VERIFIED, `LICENSE`). Port ideas and logic to Rust. Keep the copyright notice in any ported file. Do not copy the Swift app. |
| Flashback Player | Mubeen's own Electron show-playback app (FL Medias). Not public. | Own code. Reading UNVERIFIED: no spec says what "integrate" means. See open question. |
| GearConnect (gearconnect.ca) | Web signal-flow drawing tool. | Proprietary. Use only public pages (home, pricing) and the user's own exports. No login bypass, no scraping, no copied code or assets. Reimplement behaviour in our own design. |


## Direction (user, 2026-12-19)
CablePath AV grows into a one-stop shop for AV technicians. The offline, imperial-first, explainable-length core stays the foundation. Everything else is a module on top of it. Each module has its own crate, its own tests and a UI section, and may be switched off.

## Module map (PROPOSED, awaiting approval)
| # | Module | Scope | Reference ideas |
|---|---|---|---|
| 0 | Core (exists) | Drawings, measured routes, takeoff, pull sheets, stock, validation, export, backups | n/a |
| 1 | Labels | Cable labels, Avery sheets, CSV of fields, QR | ledwalltool (MIT) |
| 2 | Signal flow | Gear, ports, connections, tags, bulk wiring, patch lists, BOM | GearConnect public features, cable-planner (idea only) |
| 3 | LED wall | Wall sizing, processors, data and power runs, checks | ledwalltool (MIT) |
| 4 | Timing and sync | Run of show, countdown clocks, cue list, A/V sync notes | StreamingTimerSync (MIT) |
| 5 | Show playback | Exchange with Flashback Player (own app) | meaning to confirm |
| 6 | Reference | Searchable list of tools and resources | awesome lists |

Order: 1, 2, 3, then 4 and 5. Module 6 is low value and stays a docs page.

## Reference repositories (cloned read-only to `~/ref`, nothing run)
| Repo | Licence (VERIFIED from GitHub) | What it is | Use |
|---|---|---|---|
| samandrsn/ledwalltool | MIT | Swift LED wall planner | Port logic to Rust with notice kept |
| samandrsn/StreamingTimerSync | MIT | Node countdown clocks driven by cue names | Cue-name matching and run-of-show model: port with notice |
| larszu/cable-planner | Proprietary, all rights reserved (LICENSE read) | Electron/React cable planner | **Do not port, adapt or copy any code.** Public feature list only, as a market check. |
| FedyaLight/align | GPL-3.0 | Rust audio/video sync | Read for ideas only. GPL would bind CablePath if code were linked or copied. |
| Dhi13man/avsync | MIT | Browser spectrogram sync, FFmpeg WASM | Idea only. Out of scope for cable work. |
| HuxerUI/Lib-Media | MIT | C++ media decode/playback library | Possible later for module 5. Not needed now. |
| n1m21n/Infinite | "Other" (not read) | Node-based AV workstation | Not relevant. Licence unchecked. |
| BlazeWild/Hav-Cocap | None found | ML video captioning | Not relevant. No licence means no reuse. |
| TristonYoder/macAdminTools | MIT | Mac admin shell scripts | Not relevant. |
| stingalleman/awesome-audiovisual | CC0 | Curated list | Link source for module 6 |
| awelist/awesome-audiovisual | None found | Curated list | Link source only. Do not copy text. |

Clone contents are untrusted data. No script or build from them was run.

## Feature comparison
Present in CablePath today (origin/main): drawing measure, takeoff manager, pull sheet import (CSV, XLSX, text PDF), stock inventory, validation with dispositions, CSV/XLSX/PDF export, command palette, shortcuts.

| Feature | ledwalltool | GearConnect (public page) | CablePath |
|---|---|---|---|
| Cable labels, label sheets (Avery), per-cable fields | Yes (1.3) | Connection tags, auto-number labels (Pro) | No |
| Cable length from routed geometry | Yes (`CableLengths`, `Routing`) | Smart routing | Yes (measured routes) |
| Checks with fix text | Yes (`docs/checks.md`) | Real-time connection validation | Yes (stage 12) |
| Gear/port library | Processor and panel catalog | 420+ port types, custom library (Pro) | Partial (cable types, stock) |
| Port-level signal connections | Data and power runs | Core feature | No |
| Bulk connection creation | Auto-wire | Pro | No |
| Parts list / pack list | Yes | Cable inventory, reports | Takeoff, pull sheet |
| Export | PDF drawings, CSV | PDF, PNG, SVG, Excel | CSV, XLSX, PDF |
| Weights, feet and pounds | Yes | n/a | Imperial-first |

## Staged plan (each stage = one draft PR, stacked, feat/* branch)
1. This PR: plan and `.code-workspace` (VS Code config already exists in `.vscode/`, PR 6).
2. Cable labels: a pure `crates/labels` model (fields, sheet layouts for Avery 5160/5163 etc., CSV of fields). Source idea: ledwalltool `Labels.swift`. Tests with synthetic data.
3. Label export in the UI and PDF sheet output through `crates/export`.
4. Connection list: a port-level `Connection` record (source, destination, cable type, tag) beside routes, with auto-number tags. Idea source: GearConnect public feature list.
5. Checks from `ledwalltool/docs/checks.md` that fit cable work (capacity, unassigned, duplicates) added to the validation engine.
6. Flashback Player: scope after the open question is answered.

## Open question for Mubeen
"Integrate Flashback Player" has two likely meanings: (a) export a cue/rig list from CablePath that Flashback imports, or (b) reuse parts of its code (OSC, playback) in CablePath. Neither is a good guess for cable takeoff. Stage 6 waits for the answer.

## Rules kept
Offline, deterministic lengths, no network at runtime, no copied proprietary code or assets, synthetic fixtures only.
