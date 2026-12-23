# Right-click menus for every workspace (2026-12-23)

- **Owner:** Claude (thread "Extend right-click menus to every workspace")
- **Status:** PARTIALLY VERIFIED. Unit tests, i18n scan and wasm clippy for `ctx_menu.rs` pass; no real-window run.
- **Scope:** extend `ctx_menu.rs` (no second system). Inventory and limits: `docs/ui/context-menus.md`.

## Files changed
- `apps/desktop-ui/src/ctx_menu.rs`: page menus for every section, row copy, `destructive` asks, takeoff multi-select and bulk entries, two tests.
- `apps/desktop-ui/src/i18n_en.rs`: 12 entries.
- `apps/desktop-ui/src/shell.rs`: one-line build fix (`flashback_ui` renamed by PR 276); identical to the fix another thread is landing.
- `docs/ui/context-menus.md`, this file.

## Checks
- `cargo test -p cablepath-desktop-ui --lib ctx_menu`: 4 passed. `--test i18n`: 6 passed. VERIFIED.
- `cargo clippy --target wasm32-unknown-unknown`: no finding in ctx_menu.rs. With `-D warnings` it fails on two pre-existing `collapsible_if` in `rigging_ui.rs` (not mine, owned by another thread).
- NOT RUN: real window or browser right-click on each page, keyboard walk, English visual check, edge placement, Tauri crate build, Windows/macOS.

## Not done (see doc)
Rigging and AV OFFICE import menus (another thread is rebuilding those pages); Media Server (player's own menus); spec items with no backend; submenus.

## Next step
Run the Tauri window E2E (`scripts/e2e`) and right-click each section; after the rigging PR merges, hook its rows.

## Storage & Cleanup Report
- Disk before: 8.9 GB used of 252 GB. After: 12 GB used (58 GB available); target/ is 2.6 GB (under the 5 GB flag).
- Storage recovered: none; no cleanup run. Cargo target kept for rebuild speed.
- Build artifacts removed: none. Intentionally skipped: `cargo clean` (not oversized).
- Remaining oversized directories: none.
- Recommended: none.
