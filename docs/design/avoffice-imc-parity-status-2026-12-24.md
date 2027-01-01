# AV OFFICE and I MISS CUE: parity status on 2026-12-24

Updates `avoffice-imc-parity-matrix-2026-12-22.md` (same row ids). Status is from a code search
of main plus the checks named in each handoff. Nothing here was run in a real Windows window
(NOT RUN) unless a row says otherwise. "Catalogue" below means the AV OFFICE device catalogue
added in this change (`crates/library/data/avoffice-catalog.json`).

## Closed by this change
| Row | Function | Now |
|---|---|---|
| A4 | Device library by category, search | 431 models in 31 categories in the Gear page catalogue (kind filter, search) |
| A5 | Models per product line, rack units | brand, model, rack units and weight on every model; width class kept in the data file only |
| A6 | Typed ports, out-to-in rule, same-family rule, adapters | 29 connector types, 16 cable families; 6,489 catalogue ports; adapter rules unchanged |
| A7 | Cards per processor slot | 22 devices with slots, 45 cards; slots check card type and the "only these cards" lists; shipped cards added with the device |
| A9, A12 | Generic device, cameras, CCU, RCP, recorders, frame sync, media servers with real ports | in the catalogue with their ports |
| A13 | Fibre connector and mode | family Fibre (mode not given by the catalogue); SFP, opticalCON, generic fibre |
| A28 | Lens list per projector | 18 projectors with lens lists |

Ports whose family can only be read from the label (a BNC called "OUT 3", a DIN, a Sub-D, a
Phoenix) are marked "à confirmer" and never silently accepted as certain.

## Closed after the first version of this file (2026-12-24 and 2026-12-25)
| Row | Function | Now |
|---|---|---|
| A8 | Matrix routing, resolution inheritance | `Item::routes`, `Gear::resolution_at`, "Routage matriciel" table (PR 312) |
| A10 | Groups that move together | "Déplacer le groupe ensemble" on the diagrams, `Gear::move_group` (PR 314); drag itself NOT RUN |
| A11 | Per-port IP, resolution, frequency | `PortInfo` on the Gear page; port IPs in the IP list (PR 308) |
| A14 | Software licence lines | gear list, CSV and PDF (PR 311) |
| A18 | Half to fifth width devices | `rack_parts` from the catalogue fills the Racks form (PR 318) |
| M19 | Smode bridge script | copy button on the Servers panel (PR 308) |
| A19 | Stacking racks and cases | `Rack::on`, "Posée sur" on the Racks page (2026-12-28; NOT RUN in a real window) |
| A20 | Patching from the rear | "Panneau arrière" of the chosen device on the Racks page; same patches as the Gear page. No panel drawing or photo overlay (2026-12-28; NOT RUN) |
| A2 | Locks per device and area | `Item::locked`, Lock buttons on Equipment; refused by `Gear::check_locks` on save and `.avoffice` import. Rack positions are not locked; not a security boundary (NOT RUN in a real window) |
| A40 | Library overrides across projects | "Corriger le modèle de bibliothèque" on Equipment: maker, name, height, weight, kept on the computer. No port edits or new models (NOT RUN in a real window) |

## Already in StageBay (code present, NOT RUN in a real window)
A1, A3 (project, FR/EN), A15 sub-diagrams and MASTER (PRs 245 to 266), A16 power load percent
(PR 273), A17 racks and drag placement (PRs 244, 255, 259), A22 to A26 LED (ledwall crate),
A32 to A34, A36 gear list with bundles, spares, case ranges (PR 249), A38 IP list (PR 244),
A39 exports, A41 `.avoffice` reader and staged Gear import (PRs 212, 226, 259), M1 to M5 servers
(slice S), M6 to M15 cue engine, M16 cue sheet PDF, M17 save.

## Still missing
| Row | Function | Note |
|---|---|---|
| A21 | Front/rear rack drawings | not started |
| M18 | I MISS CUE show `.json` reader | blocked: no sample file |
| P1, P2 | Findings model, cross-module sync | see "panels talk to each other" below |

## Out of scope by Mubeen's decision (2026-12-22)
A27, A29, A30 CAD drawing editor and views; A35 deliveries.

## Source and rights
The catalogue was read from Mubeen's own AV OFFICE install, with his approval to copy the
device library and LED tile table into the public repo as spec data (2026-12-23). The
extractor is `scripts/avoffice-library/extract.mjs`; the bundle itself is not committed. Every
catalogue figure is a snapshot value, stated on each model as its source.
