# ADR-0013: GDTF and MVR import as native Rust adapters

- Status: **PROPOSED**, approved to start by Mubeen on 2026-12-22 ("go" to the repo audit's six recommended answers). Source: `docs/research/repo-audit/` (python-gdtf, python-mvr).
- Scope: lighting fixtures and rigs only. CADcraft stays the drawing environment; no DWG or AutoCAD work.

## Decision
1. Read **GDTF** (fixture types) and **MVR** (rigs) natively in Rust: `crates/gdtf` (this slice), `crates/mvr` (next). Port, do not wrap: the Python libraries are MIT and about 6,400 lines, and the crates.io `gdtf` crate's licence and coverage were never verified. No Python at runtime.
2. Adapters are pure: bytes in, plain structs out. Raw values stay next to typed ones, and every result carries the SHA-256 of the file, so a reviewer can see what was read (CLAUDE.md: preserve originals and raw parsed values).
3. Imports are **staged**: parse, show a diff against the equipment tables, user confirms, one transaction writes. This slice stops at parse; staging and the migration come with the equipment-table work (roadmap phase 2).
4. Hostile input is expected: archive size, entry count, uncompressed `description.xml` size, XML depth and element count are limited; DOCTYPE is refused; only `description.xml` is read and nothing is extracted, so entry names cannot escape. Odd names become warnings.
5. Nothing is guessed. A bad `Offset` or `DMXBreak` is kept raw, warned about, and left out of the footprint. A missing size is 0, never invented. Power is not typed until the spec element is confirmed; it is kept verbatim in `properties`.
6. Units: GDTF sizes are metres and weights kilograms in the file; they cross into StageBay's measurement service only through its explicit conversions (a later slice).
7. User-supplied files only. GDTF Share's terms are unread, so StageBay neither scrapes nor bundles it. `.qxf` import (QLC+, Apache-2.0) is a separate, later decision about fixture-file provenance.

## Consequences
- Fixture weight, wattage (when confirmed), mode footprint and size can feed Equipment, Power, Rigging and Networking checks without a second data entry.
- Verified: 8 synthetic-fixture tests (`cargo test -p cablepath-gdtf`). **Not verified:** any real manufacturer `.gdtf`; GDTF 1.0 and 1.1 files; the exact element holding power consumption; geometry trees (not read yet).
- MVR next: same limits, plus a match from each fixture to its GDTF by file name, and matrices through the unit layer.

## Rejected
Wrapping Python (offline and install weight); using `gdtf` from crates.io unvetted; embedding BlenderDMX (GPL-3.0); bulk-copying fixture libraries.

## Update 2026-12-22: staged import and equipment library (slice 3)
- `crates/equipment`: GDTF fixture type to the stored shape. Weight in whole grams, sizes in whole millimetres, each by one named function (`kg_to_g`, `m_to_mm`) that rounds to nearest and refuses negative, non-finite or absurd values. Raw `PhysicalDescriptions/Properties` stay verbatim. `diff` marks each incoming type `add`, `changed` or `unchanged` against stored ones, and never mentions stored types missing from the import (nothing is deleted).
- Migration 27 (main had 26 and no open PR used 27): `equipment_types`, append-only `equipment_type_revisions` (SQL triggers refuse update and delete), `import_batches`, `import_staged_rows`.
- Flow: stage (writes nothing to the library) then accept or skip each row, then apply in one transaction. Apply refuses while any row is undecided, and refuses with nothing written if the library moved since staging (`Stale`). A change adds a new revision; the old one stays. Discard writes nothing.
- Not done: app-core commands, UI, MVR joins (matching items to types), units for MVR positions.
