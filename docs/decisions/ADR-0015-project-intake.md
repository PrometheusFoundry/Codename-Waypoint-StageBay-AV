# ADR-0015: Project intake from dropped files

- Status: **PROPOSED**. Requested by Mubeen on 2026-12-26: when a project is created, drop pull sheets, plans and other documents on it, and let StageBay fill the diagram, Cable Path and the video panel from them.
- Builds on: ADR-0005 and ADR-0006 (workbook and PDF pull sheets), ADR-0011 (several drawings), ADR-0014 (AV OFFICE library).

## Decision
1. **One place, on the Projects page**, for any open project: three drop areas (pull sheets, plans, other documents) and a file picker. The area only sorts what is shown; the file's own content decides what it is (`cablepath_intake::detect`), and the operator can change it.
2. **Nothing is written before a review.** Dropped files are copied to a staging folder outside the project. The review lists what would be added; *Apply* writes, *Discard* removes the copies.
3. **Rules, not a model.** `crates/intake` is pure: fixed French and English word tables with a version (`INTAKE-…`), no network, no AI. What it cannot read is listed with its reason. What it does not recognise, or is not sure of, is shown and not ticked. Every line below the header ends in the equipment or in the skipped lines. One worksheet is read; others that hold a list are named.
4. **What each file fills:**
   | File | Goes to |
   |---|---|
   | Equipment pull sheet (PDF, Excel, CSV: quantity and product) | Gear, so the diagram, racks and gear list; video and audio presets below |
   | Cable pull sheet (cable, from, to) | the existing planned-cable import, with its own rules |
   | DWG or DXF | a Cable Path plan (`add_drawing`) |
   | `.avoffice`, `.ledwall` | the existing imports |
   | Anything else | kept with the project as an original, not read |
5. **Video preset.** A projection screen becomes a screen of the LED wall and video project; its size is read only when the name writes it with a unit (`9' x 16'`), else the operator types it. A projector becomes a projection setup, with the throw range when exactly one projector lens is on the sheet and the image width when exactly one screen size is. The **distance stays 0, which that page shows as unresolved**. An LED tile needs its columns and rows typed: a count of tiles is not a wall shape. Pixels taken from a word such as `4K` are marked as assumed.
6. **Audio preset.** Microphones name the first console channels, only in a project that has no saved strips.
7. **Library match** needs the model's own words plus its brand, or an unmistakable name. A longer variant (`… Pro`) or two equal candidates are suggestions the operator picks from. Without a match: the neutral projector, camera or display template, else an item without ports.
8. **Never overwrite, never remove.** Item ids come from the product name (`ps-<name>-<n>`). An id already in the project is left as it is and counted as present, so applying the same sheet twice adds nothing. A lower quantity on a later sheet is reported only. A product new to the project with more than 50 units is one grouped item; a product that already has unit items always continues by unit, so crossing the limit never counts twice.
9. **Traceable.** Originals are registered as read-only copies. One JSON document per project (`intake_project`) keeps, per apply: files with SHA-256, rules version, every line read with its row, page and raw cells, the operator's choices and the ids created.
10. **All or nothing** for what one *Apply* writes to gear, video, projection, audio and the intake record: one transaction. Drawings and cable sheets go through their own existing transactions, and each file reports its own result.
11. No cable length is read or filled by any of this.

## Consequences
- Adding a word or a product kind is one table entry and a rules version bump.
- PDF plans are kept as documents: they cannot be traced on. Scanned pull sheets (no text) are refused by the PDF reader with its message.
- Lighting fixtures go to Gear without mode or address: a pull sheet does not state them.

## Rejected
- A language model reading the sheet: not deterministic, and the app must run offline.
- Applying at drop time: an unreviewed import can fill a project with wrong equipment.
- Reading a cable count or a length from the equipment list: a list of spools is not a set of runs.
