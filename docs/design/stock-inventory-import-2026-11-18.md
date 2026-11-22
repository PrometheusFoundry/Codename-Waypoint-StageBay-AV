# Stock inventory import and cable types (GIDEON spec, 2026-11-18)

## Background
Mubeen's crews work in feet and inches. On 2026-11-18 he shared the full TKNL inventory export (`ProductList.csv`, 1 677 products) and chose, on a decision card, **"Import the CSV in the app"**:
- the app reads the export locally and offline;
- the user reviews a diff before applying it;
- the file never goes in git.

The real file is not in the repo. Tests use a synthetic CSV written for the purpose, with made-up product IDs and names in the same format.

## Source format (observed, the real file is not committed)
- UTF-8 with a BOM, comma-separated. Every field is double-quoted. A quote inside a field is `""`.
- Header: `"Product Id","Sort","Product Name","Manufacturer","Part #","Insurance","Owned","Bin","Serialized","Package Id","Product ID","Weight (Kg)","Weight (lbs)","Is Package","Has Image"`.
- Columns are found **by header name**: `Product Id`, `Product Name`, `Owned`. Any other column is ignored. A missing required column is an error that names the column.
- Empty cells may contain U+200B (zero-width space). Treat a cell that holds only U+200B as empty.
- `Owned` is an integer and can be negative (consumables).
- The cable length is the last `<int>'` or `<int>’` in the product name, in **feet**. Examples: `XLR3 25'`, `SDI 100'`, `Bobine SDI 300'`, `Socapex 2K 104'`.

## Family table (deterministic, versioned in code as `FAMILY_RULES_VERSION = "FAM-2026-11-18"`)
- Matching: on the lowercased, trimmed name. The **first** matching prefix wins, so the order matters; keep this order.

| Family | Matches | Connector |
|---|---|---|
| SDI 12G | `sdi 12g ` | BNC |
| SDI | `sdi ` + digit | BNC |
| CAT6 | `cat6 ` + digit | RJ45 |
| Ethercon | `ethercon ` + digit | etherCON |
| HDMI | `hdmi ` + digit | HDMI |
| HDMI fibre | `hdmi fibre` | HDMI |
| DVI | `dvi ` + digit | DVI |
| XLR3 | `xlr3 ` + digit | XLR3 |
| Speakon 4 | `speakon 4 ` + digit | NL4 |
| P4 | `p4 ` + digit | P4 |
| 337 | `337 ` + digit | 337 |
| DMX-5 | `dmx ` + digit | XLR5 |
| DMX-3 | `dmx-3 ` + digit | XLR3 |
| Socapex 1K | `socapex 1k ` + digit | Socapex |
| Socapex 2K | `socapex 2k ` + digit | Socapex |
| TL3 | `tl3 ` + digit | TL3 |
| TL4 | `tl4 ` + digit | TL4 |
| Truecon | `truecon ` + digit | powerCON TRUE1 |
| UG (Edison) | `ug ` + digit | NEMA 5-15 |
| Camlock | `camlock` | Camlock |
| Bobine SDI | `bobine sdi ` | BNC |
| Bobine CAT6 | `bobine cat 6` or `bobine cat6` | RJ45 |
| Bobine fibre MM | `bobine fibre multimode` | fibre |
| Bobine fibre SM | `bobine fibre single` | fibre |

- A product that matches a family but has no `N'` length (`HDMI court`, `SDI patch`) is listed as **"sans longueur"** in the review and is never put in a catalog.
- A product that matches no family is ignored, and the review shows only the count of ignored products.
- Lengths are exact: `feet * 304_800` µm, in integer arithmetic with checked multiplication. Over i64 is an error, never a wrap.
- Duplicate lengths in one family (for example `UG 25'` and `UG 25' @ box`) collapse into one catalog length. The review keeps both products and sums `Owned` across them. That sum is display information only, never used in a calculation.

## Staged import (the CLAUDE.md rule: staged, transactional, repeatable, reviewed through a diff)
1. **`preview_inventory(path)`**
   - Reads the file (absolute path, at most 16 MB, read-only) and hashes it with SHA-256. The proposed revision is `INV-<sha12>`.
   - Returns `InventoryPreviewDto`:
     - families, each with its lengths (µm) and owned sums
     - "sans longueur" products
     - the ignored count
     - **diff against the applied inventory**: per family, added lengths, removed lengths, and whether the family is new or removed
   - Nothing changes yet.
2. **`apply_inventory()`**
   - Applies the last preview atomically.
   - Each family becomes a `StockCatalog { revision: "INV-<sha12>/<family>", lengths }`.
   - The same file again gives the same revision and an empty diff.
3. **Cancel:** the preview is dropped.

Persistence in the project store (migration) is OUT of scope here. The applied inventory lives in the app session and is labelled "en mémoire". A store migration follows in a later PR.

## Cable type per route
- **`set_route_cable_type(route_id, family | null)`** on the plan session.
  - With a family set, the route is calculated with that family's catalog, using the existing `SmallestAtLeastRequired` policy. There is no new calculation rule.
  - Without a family, the existing default catalog `CAT-2026-01` is used as today.
  - Traceability: `catalog_revision` already names the catalog in every result.
- **New `RouteSummary` fields:** `cable_type: Option<String>` and `connector: Option<String>`, both `#[serde(default)]`.
- **Length too long:** if the required length exceeds the family's longest stock, the existing `STOCK_EXCEEDS_MAX` error shows. Joining several cables is a separate rule that needs Mubeen's approval; do not build it.

## UI (French, ft-in default)
- **Réglages → "Inventaire des câbles":**
  - a path field, plus "Prévisualiser" (in Tauri);
  - in the browser demo, "Inventaire de démo (synthétique)" loads the embedded synthetic CSV.
  - The review table: family, connector, lengths in ft-in, possédé (sum), and diff chips (+ ajouté / − retiré / nouveau).
  - A "sans longueur" list, the ignored count, and the buttons "Appliquer" and "Annuler".
  - After applying, a chip shows "Inventaire INV-xxxxxxxx · N familles · en mémoire".
- **"Détails du parcours":**
  - "Type de câble" becomes a live `<select>` of the applied families when an inventory is applied (otherwise the disabled "à venir" control stays).
  - "Connecteur" is read-only, from the family.
  - "Cheminement" stays "à venir".
- **Takeoff table:** the "Type de câble" column shows the route's family.
- **Qté:** stays "à venir". Quantity needs Mubeen's decision.

## Checks
- **Inventory crate tests:**
  - the CSV parser: quotes, `""`, BOM, U+200B, CRLF;
  - required columns by header;
  - the family table (one test per family plus the order cases `sdi 12g` vs `sdi`, `dmx-3` vs `dmx`);
  - `’` vs `'`, and "sans longueur";
  - duplicates, negative owned, overflow;
  - the revision is deterministic, and the diff is right (added, removed, new family, re-import of the same file gives an empty diff).
- **app-core tests:** preview → apply → set cable type → the result uses `INV-…/XLR3` and picks 50' for a 40 m route, or `STOCK_EXCEEDS_MAX` when longer than 100'. The same-file re-import is a no-op.
- **Render tests:** the review table, the live select when an inventory is applied, and the disabled "à venir" control when none is.
- **Gates:** clippy wasm demo, clippy wasm tauri, clippy workspace all-targets (`-D warnings`, with a temporary empty `apps/desktop-ui/dist` for the Tauri crate), and `fmt`. No `style="`.
- **Browser demo:**
  1. Load the demo inventory, then Appliquer.
  2. Trace RACK-01 → SPK-L and set the type to XLR3. Touret 50' 0" (40 m = 131' 2 13/16"↑ exceeds 100', so this one shows STOCK_EXCEEDS_MAX; check that it is shown honestly).
  3. Trace RACK-01 → PJ-01 (7 m), set SDI, and expect Touret 25' 0".
