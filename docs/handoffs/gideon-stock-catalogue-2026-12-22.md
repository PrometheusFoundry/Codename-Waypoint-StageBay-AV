# Handoff: stock catalogue (whole product export) and staged store

- Owner: GIDEON (lead session), 2026-12-22
- Scope: slice 1 of the proposal in `docs/research/repo-audit/inventory-csv-mapping.md`. Pure reader, store migration and staged apply. No app command or screen yet.

## Files changed
- `crates/inventory/src/catalog.rs`, `tests/catalog.rs`: `parse_catalog` (same bytes and revision id as `parse`), `diff_catalog`. Zero or blank weight is unknown, negative `Owned` is kept and flagged, `Sort` and package columns stay raw, duplicate ids keep the first row and are reported.
- `crates/project-store`: migration 29 (`stock_items`, append-only `stock_item_revisions`), `stock.rs` (`stage_stock_import`, `apply_staged_stock_import`, `list_stock`, `stock_history`). Batches reuse `import_batches` and `import_staged_rows` with kind `inventory-csv`; deciding and discarding reuse the equipment functions. `pending_equipment_batch` now only sees `gdtf` batches. The three rewind tests also drop the migration 29 tables.

## Checks
- `cargo test -p cablepath-inventory`: pass (4 new, existing 90).
- `cargo test -p cablepath-project-store`: pass, including 2 new stock tests (staging writes nothing, all-or-nothing apply, revisions, stale refusal).
- clippy clean on both crates. Synthetic rows only; the real export was never copied into the repo.

## NOT RUN / UNVERIFIED
- App-core commands, Tauri commands and a screen for the catalogue (next slice).
- The real export was only analysed outside the repo; `parse_catalog` on it was not run in CI.
- Meaning of `Sort`, `Package Id` and negative `Owned` is still unconfirmed with the owner.
- Equipment-to-stock linking (reviewer-confirmed) is not built.

## Next step
App-core `stage_catalogue`, `decide`, `apply`, then a page next to the equipment page. Ask the owner about `Sort`, `Package Id` and negative stock first.
