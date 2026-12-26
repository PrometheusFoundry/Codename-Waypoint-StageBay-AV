# LED wall: edit a custom screen in place

- Owner: LED wall rebuild thread
- Date: 2026-12-26
- Scope: StageBay addition (custom projection screens, see ledwall-custom-screens-2026-12-25.md): the pencil button on a listed screen loads it into the form; Save replaces it and keeps its comp placement; Cancel leaves it as is.

## Files changed
- `apps/desktop-ui/src/ledwall_ui.rs`: `scr_edit` signal, pencil button, Save and Cancel, `shown_number`. Same validation as Add.
- `apps/desktop-ui/src/i18n_en.rs`, parity matrix row 26.

## Checks
- VERIFIED (Linux): desktop-ui `i18n` 7 and `ledwall_ui` 7; Chromium run against the real core: add a screen, edit name and size, save, the list holds one screen with the new values. Screenshots: `ledwall-rebuild/slice4i`.
- NOT RUN: Tauri window, Windows, macOS, comp placement kept after edit (kept in code, not exercised in the browser), workspace clippy.

## Storage & Cleanup Report
- Disk: about 19 GB used of 252 GB before and after; nothing recovered or removed.
- Remaining oversized: `target/debug` about 8 GB (over the 5 GB flag); `cargo clean` skipped, not justified.
