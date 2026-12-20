# Handoff: right-click menu on takeoff rows (2026-12-20)

Owner: Claude (thread "Build StageBay Resolve-style UI"). Scope: `apps/desktop-ui` only.

## What changed
- `takeoff.rs`: right-click on a cable row opens a menu at the pointer (`row_menu`): "Cadrer sur le plan" (same call as a row click, which frames the route) and "Copier l'identifiant" (clipboard, window build only). Backdrop click or a second right-click closes it.
- `style.css`: `.ctx-backdrop`, `.ctx-menu`. `i18n_en.rs`: two entries.
- No remove action: the only backend removal is the last-cable undo, already in the Edit menu (PR 107). No lengths are touched.

## Checks
VERIFIED (cloud): 233 tests pass, clippy -D warnings clean, wasm `--features tauri` check passes, fmt clean.
NOT RUN: real window right-click, clipboard write, Windows/macOS.

## Next
Per-row remove needs a core command; saved named layouts; detachable panels; general undo/redo design.
