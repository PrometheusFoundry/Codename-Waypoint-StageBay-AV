# Handoff: Inventaire page (stock catalogue import in the app)

- Owner: GIDEON (lead session), 2026-12-23
- Scope: app-core methods, DTOs, six Tauri commands and an "Inventaire" page on top of the stock catalogue store (migration 31).

## Files changed
- `crates/app-dto/src/stock.rs`, `crates/app-core/src/stock.rs` (stage a product export CSV, decide one or all rows, apply, discard, list; French errors), `crates/project-store/src/stock.rs` (`pending_stock_batch`).
- `apps/desktop-tauri/src-tauri/src/lib.rs`: `ws_stock_catalogue|stage|pending|decide|apply|discard`, file dialog kind `stockcsv`.
- `apps/desktop-ui`: `stock_ui.rs` (search list fills the page, import and review card on the right), `Section::Stock` under the Project workspace, English strings.

## Behaviour
- The export is copied into the project, read as data, and compared with the catalogue. New, changed and unchanged counts are shown; the first 300 new or changed rows can be decided one by one, all of them with "Tout accepter" or "Tout ignorer". Apply is disabled until every row is decided and writes in one transaction.
- Weight 0 is unknown, negative quantities are kept and flagged, products absent from a newer file are kept, nothing is deleted. `Sort` and package columns are stored raw.

## Checks
- app-core `stock_import` (2 tests), desktop-ui `stock_ui` (3), i18n scan, workspace_ui: pass.
- The real export was staged and applied once in a throwaway test outside the repo (removed afterwards): 1,672 products, 46 negative quantities, apply under 0.1 s. VERIFIED for that file on Linux; no row was copied into the repo.

## NOT RUN
- Tauri crate build (GTK missing in the cloud), a real window, the native file dialog, Windows, macOS.
- Browser walkthrough of the page; linking stock items to GDTF equipment types; package tree.

## Next step
Run the page on the PC with the real file, then add reviewer-confirmed links between stock items and equipment types.
