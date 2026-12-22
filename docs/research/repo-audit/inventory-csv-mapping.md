# Rental-house product export: structure and mapping to the equipment library

Date: 2026-12-22. Status: PROPOSED (nothing built from this note yet).

The file was supplied by the project owner and is real company data. It is **not** in the
repository and no row, name, part number or count of owned units is quoted here. Only the
structure, and coarse proportions rounded to the nearest few percent, are recorded. Tests must
use invented rows.

## What the file is (VERIFIED by reading it)

- One CSV, UTF-8 with a byte-order mark, every field quoted, 15 columns, about 1,670 product rows.
- Several columns use a zero-width space (U+200B) as their "blank" marker, not an empty string.
  A reader must treat it as blank.
- `Product Id` (integer, unique) and `Product ID` (hex-like, unique) are two different columns whose
  names differ only by case. The existing adapter already matches names case-sensitively.

| Column | Content seen | Fill | Maps to |
|---|---|---|---|
| Product Id | unique integer | all rows | stable key of a stock item (already used by the stock-inventory adapter) |
| Product ID | unique hex-like id | all rows | kept raw as `vendor_ref`; meaning unconfirmed |
| Sort | integer, 2 to 3 digits, about 85 distinct | all rows | display order or category code; **not** a category name (UNVERIFIED which) |
| Product Name | free text | all rows | name; not unique (about 4% of names repeat), so never a key |
| Manufacturer | text | about 57% | manufacturer; blank for the rest, stays blank |
| Part # | text | about 95% | manufacturer part number, the best join key to a GDTF fixture |
| Insurance | blank or `X` | one row | not used |
| Owned | integer | all rows | owned quantity; about a quarter are 0 and a few dozen are **negative** |
| Bin | blank or short code | about 3% | storage bin |
| Serialized | blank or `X` | about 41% | whether units carry serial numbers (the serials are not in the file) |
| Package Id | integer, 0 = none | all rows | membership in a package (about 110 member rows) |
| Is Package | Yes / No | all rows | row is a package (about 110 rows) |
| Weight (Kg), Weight (lbs) | numeric, 0 = no weight | about 4% above 0 | weight; the two columns agree on every row |
| Has Image | Yes / No | all rows | flag only; no image in the file |

Not in the file: category names, dimensions, power draw, connector types, price, DMX footprint,
serial numbers, supplier.

## Rules that follow from the data

1. **Weight 0 means unknown, not zero.** It maps to `None` (shown "inconnu"), never to 0 g. When
   a weight is present it is read from kg and rounded to whole grams (`equipment::kg_to_g`); the lbs
   column is only a cross-check.
2. **Negative `Owned`** is kept as read and flagged in the review; it is never clamped to 0.
3. **`Owned` is stock information**, not a property of the equipment type. It lives with the stock
   item, as the existing adapter already treats it (display only, never in a calculation).
4. **Packages**: `Package Id` did not match either id column in this export, so the package join is
   UNVERIFIED. Keep `Package Id` and `Is Package` raw and show them; do not build a tree until a
   rule is confirmed with the owner.
5. About a quarter of names carry a cable length token. Those rows are already turned into cable
   families and exact stock lengths by `cablepath-inventory` (rules `FAM-2026-11-18`). That behaviour
   must not change.

## One inventory, not two

`crates/inventory` already reads this very export and applies it as the project's stock
(`inventory_source_id`, revision `INV-<sha12>`). The proposal keeps that as the single source:

- Add `parse_catalog(bytes)` next to `parse`. It reads the same bytes and returns **every** row with
  its raw cells and the typed fields above. `parse` stays as it is; both views carry the same
  revision id.
- Store stock items with the staged-import pattern already used for equipment (ADR-0013): stage,
  per-row accept or skip, one transaction, append-only revisions, `Stale` refusal if the project
  moved. A product missing from a newer export is listed as "absent from this export" and is
  **never deleted**.
- Equipment types (from GDTF) and stock items stay separate tables. A reviewer may link them
  (match suggestion by manufacturer and part number against the GDTF name, always confirmed by a
  person, never applied silently). Weight conflicts are shown as differences, not overwritten.
- Reuse `import_batches` and `import_staged_rows` with a new `kind` (`inventory-csv`); only the
  payload differs.

## Gaps to report

- No category names: the Sort number needs the owner's meaning, or categories must be assigned in
  StageBay.
- 43% of rows have no manufacturer and most weights are 0, so weight totals for rigging will be
  mostly "unknown" until fixtures are linked to GDTF types or weights are entered.
- No power, dimensions or connector data: those only come from GDTF or by hand.
- Package structure unresolved (see rule 4).
- Serial numbers are not exported, so serialized items can only be counted.
- Negative quantities need a decision (data error or backorder).

## Next step

Ask the owner what `Sort`, `Package Id` and negative `Owned` mean, then build `parse_catalog` and
its staged import on synthetic rows. Not built, not run.
