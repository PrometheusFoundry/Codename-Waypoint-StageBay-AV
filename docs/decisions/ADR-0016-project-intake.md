# ADR-0016: Project intake from dropped files

- Status: **PROPOSED**. Requested by Mubeen on 2026-12-26: when a project is created, drop pull sheets, plans and other documents on it, and let StageBay fill the diagram, Cable Path and the video panel from them.
- Builds on: ADR-0005 and ADR-0006 (workbook and PDF pull sheets), ADR-0011 (several drawings), ADR-0014 (AV OFFICE library).

## Decision
1. **One place, on the Projects page**, for any open project: three drop areas (pull sheets, plans, other documents) and a file picker. The areas only name what to drop: every one takes every file. A DWG, DXF, `.avoffice` or `.ledwall` file is recognised by its extension; a table (CSV, text, Excel, OpenDocument, PDF) by what it holds (`cablepath_intake::detect`). The operator can change the kind.
2. **Nothing is written before a review.** Dropped files are copied to a staging folder outside the project. The review lists what would be added; *Apply* writes, *Discard* removes the copies. The copies are also removed when the application closes; folders left by a crash are removed at the next start. An *Apply* names the session and revision it was decided on and is refused on any other.
3. **Rules, not a model.** `crates/intake` is pure: fixed French and English word tables with a version (`INTAKE-…`), no network, no AI. What it cannot read is listed with its reason. A product is ticked when it is a device and its kind is certain, or when its name is exactly a catalogue model (an exact model settles what it is, even when the words alone did not). Anything else is shown and not ticked. Every line below the header ends in the equipment or in the skipped lines. One worksheet is read; others that hold a list are named.
4. **What each file fills:**
   | File | Goes to |
   |---|---|
   | Equipment pull sheet (quantity and product) | Gear, so the diagram, racks and gear list; video and audio presets below |
   | Cable pull sheet (cable, from, to) | the existing planned-cable import, only when the project has no planned lines and the columns are recognised |
   | DWG or DXF | a Cable Path plan (`add_drawing`) |
   | `.avoffice` | the existing import (equipment, diagram cables, racks, LED walls, networks), announced with its counts |
   | `.ledwall` | the existing import, only into a project with no LED project |
   | Anything else | kept with the project as an original, not read |
5. **Video preset.** A projection screen becomes a screen of the LED wall and video project; its size is read only when the name writes it with a unit (`9' x 16'`), else the operator types it. Its pixels are 1920 x 1080 when no word of the projectors gives them; screen pixels are always marked as assumed. A projector becomes a projection setup, with the throw range when exactly one projector lens product is on the sheets and it states its throw, and the image width when exactly one screen size is. The **distance stays 0, which that page shows as unresolved**; after adding setups the page links there. An LED tile needs its columns and rows typed: a count of tiles is not a wall shape.
6. **Audio preset.** Microphones name the first console channels (at most 32), only in a project that has no saved strips.
7. **Library match** needs the model's own words plus its brand, or an unmistakable name. A longer variant (`… Pro`) or two equal candidates are suggestions the operator picks from. Without a match: the neutral projector, camera or display template, else an item without ports.
8. **Never overwrite, never remove.** Item ids come from the product name (`ps-<name>-<n>`). An id already in the project is left as it is and counted as present, so applying the same sheet twice adds nothing. A screen, projector or LED wall an earlier apply made is not made again, even if it was renamed or deleted since. A lower quantity on a later sheet is reported only. A product new to the project with more than 50 units is one grouped item; a product that already has unit items continues by unit, so crossing the limit never counts twice, and the apply is refused when that would mean more than 500 units. **Planned cable lines are never replaced by the intake**: a sheet for a project that has some goes to the sheet review, which compares line by line.
9. **Traceable.** Originals are registered as read-only copies. One JSON document per project (`intake_project`) keeps, per apply: the rules version; each file's name, SHA-256 and kind; every equipment line read with its file, row, page, written quantity, name and raw cells; the operator's choices; and what was created (equipment ids, screen, projector and wall ids with their names, channel names).
10. **Order and transactions.** A backup is made first; if it fails nothing is written. Drawings, cable sheets, `.avoffice` and `.ledwall` files are then written each in its own transaction, and each reports its own result. What one *Apply* writes from the equipment lists to gear, video, projection, audio and the record is one transaction after them; if it fails, the files already written are still recorded.
11. **No length is made up.** The intake reads and fills no cable length. The length text of a cable sheet is kept as written by the planned-cable import, and a `.ledwall` file brings its own hand-typed override lengths.
12. **Bounds.** A staged file is at most 512 MB; tables are read up to 32 MB (cable sheets 16 MB); an equipment list holds at most 5,000 lines and 5,000 items; a workbook is refused before it is read when its worksheets together cover more than 6,000,000 cells or unpack past 256 MB.

## Consequences
- Adding a word or a product kind is one table entry and a rules version bump.
- PDF plans are kept as documents: they cannot be traced on. A scanned pull sheet (no text), a list that is too long or too large, or a damaged one stays a document, and the page says that no equipment was read and why.
- Lighting fixtures go to Gear without mode or address: a pull sheet does not state them.

## Rejected
- A language model reading the sheet: not deterministic, and the app must run offline.
- Applying at drop time: an unreviewed import can fill a project with wrong equipment.
- Reading a cable count or a length from the equipment list: a list of spools is not a set of runs.
