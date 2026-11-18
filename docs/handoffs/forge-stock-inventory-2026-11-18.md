# FORGE handoff: stock inventory import and cable type per route

Owner: FORGE (Sonnet 5.5). Date: 2026-11-18. Branch: feat/stock-inventory (local commit, not pushed).
Spec: docs/design/stock-inventory-import-2026-11-18.md. Skills used: none loaded (none listed in
docs/governance/skills.md were invoked; `verify`-style checks run by hand, see Checks).

## Scope
Staged CSV import of the stock inventory (preview, diff, apply/cancel), cable families as
`StockCatalog`s, a cable type per traced route, the French review UI. Domain calculation untouched.

## Files changed
- NEW crates/inventory (lib.rs, tests/inventory.rs, tests/fixtures/synthetic-inventory.csv): pure adapter
  `parse(&[u8])`, family table `FAM-2026-11-18`, `diff`, `Inventory::catalog`.
- crates/app-dto/src/lib.rs: `RouteSummary.cable_type/connector` (serde default); Inventory*Dto with
  `InventoryPreviewDto::build` and `InventoryStatusDto::from_inventory`; depends on cablepath-inventory.
- crates/app-core: new inventory.rs (`InventoryState`: preview_bytes/preview_path/apply/cancel),
  plan.rs (`set_inventory`, `set_route_cable_type`, per-route catalog), lib.rs (`AppError::Inventory`),
  tests/inventory_session.rs (12 tests).
- apps/desktop-tauri/src-tauri/src/lib.rs: commands preview_inventory, apply_inventory,
  cancel_inventory, inventory_status, set_route_cable_type, plan_state; `Stock` state in memory.
- apps/desktop-ui: new src/inventory.rs (InventoryCtl, InventoryReview, InventoryCard); details.rs
  (live select / read-only connector), sections.rs (Settings card), takeoff.rs (column), shell.rs,
  components.rs, app.rs (demo + tauri wiring), api.rs, plan_demo.rs (embedded synthetic CSV,
  per-route catalog), style.css (appended `.inv-*`), tests/render.rs (7 new tests, literals updated).
- Cargo.toml (workspace member), Cargo.lock (new crate edge; sha2 0.10.9 was already locked).

## Decisions
- sha2 is not a workspace dependency (only the excluded spike uses 0.11.1); `sha2 = "0.10.9"` is the
  version already in Cargo.lock, so no new package is fetched.
- crates/inventory depends on cablepath-domain (adapter -> domain) only to build `StockCatalog`;
  app-dto depends on crates/inventory to mirror it, so the browser demo and the desktop share the DTO code.
- Matching: exact match (prefix + digit where the table says so) beats a loose prefix-only match.
  A loose match (`HDMI court`, `SDI patch`, also `XLR3 court 25'`) is listed "sans longueur" and never
  stocked. The spec table requires a digit but also calls `HDMI court`/`SDI patch` family products; this
  reconciles both. FLAG FOR GIDEON.
- Cells are trimmed of whitespace and U+200B at both ends (not only all-U+200B cells) so a leading
  zero-width space cannot break prefix matching. Column names are matched case-sensitively
  (`Product Id` vs the real file's other `Product ID` column).
- Length: last `<int>'`/`<int>’`; a decimal (`1.5'`) or `0'` is "sans longueur"; digit-run or product
  overflow is an error naming the record.
- `Owned`: only read for products that match a family with a length; empty counts 0; a non-integer is
  an error naming the record.
- `preview_path` requires an absolute local `.csv` (no `\\` or `//`), at most 16 MB.
- A route whose family is absent from a newly applied inventory keeps its family name and is calculated
  with no catalog (`STOCK_CATALOG_MISSING`), never moved silently; the select shows it as
  "(absent de l'inventaire)".
- Spec example "50' for a 40 m route" is arithmetically wrong (50' = 15.24 m); tests use 150' for 40 m.
- After apply, an open drawing refreshes through a new read-only `plan_state` command.
- Fixture is LF (`* text=auto` in .gitattributes would rewrite CRLF); CRLF is covered by inline tests.

## Checks (run by FORGE)
- cargo test --workspace: PASS (inventory 28, app-core inventory_session 12, desktop-ui render 82; all ok).
- cargo clippy --workspace --all-targets -- -D warnings: PASS (with temporary empty apps/desktop-ui/dist, removed).
- clippy wasm demo, clippy wasm tauri (-D warnings): PASS. cargo fmt --all --check: PASS.
- grep 'style="' apps/desktop-ui/src/*.rs: empty.
- Browser demo (Playwright, scratchpad forge_inv.js, forge_f.js; screenshots scratchpad/forged/):
  Réglages > Inventaire de démo > review (24 familles, 2 sans longueur, 5 ignorés) > Appliquer; chip
  "Inventaire INV-d6269f10038a · 24 familles · en mémoire"; same file again = "aucun changement".
  C-001 RACK-01→PJ-01 (22' 11 5/8"↑ = 7 m): default Touret 32' 9 3/4"↑ (CAT-2026-01); SDI → Touret 25' 0"
  (INV-d6269f10038a/SDI), connector BNC. C-002 RACK-01→SPK-L (131' 2 13/16"↑ = 40 m) with XLR3 (longest 100'):
  NON RÉSOLU with finding STOCK_EXCEEDS_MAX INV-…/XLR3. Console errors: none. Selection survives rebuild.

## Known issues / not run
- NOT RUN: real Tauri window (preview_inventory by path, apply, plan_state refresh); only compiled and
  clippy-checked. No real inventory file was read.
- NOT RUN: Tauri command unit tests (commands are thin; logic is covered in app-core).
- The Tauri `cancel_inventory` and `inventory_status` calls are untested end to end.
- target/ hit "No space left on device" twice; debug artifacts were cleared (rebuildable).

## Remaining work / next step
1. GIDEON: confirm the loose-match rule and the trimming extension.
2. Manual acceptance in the Tauri window with Mubeen's real ProductList.csv on the PC (never in git).
3. Later PR: store migration for the applied inventory; cable chaining and quantity stay out of scope.
