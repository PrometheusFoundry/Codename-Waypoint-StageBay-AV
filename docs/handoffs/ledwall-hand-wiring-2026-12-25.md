# LED wall hand-wiring handoff

- Owner: LED wall rebuild thread
- Date: 2026-12-25
- Scope: slice 4d of the screen-by-screen rebuild after ledwalltool (MIT, Copyright (c) 2026 Sam Anderson). Custom wiring for data and power on the 2D map.

## Files changed
- `crates/ledwall/src/wiring_edit.rs` (new, pure): `begin_custom` copies the auto runs (data runs keep a pinned port), `end_custom`, `new_run`, `add_cells`, `remove_cells`, `reverse_run`, `clear_run`, `delete_run`, `set_port`.
- `crates/ledwall/src/lib.rs`: module registered.
- `apps/desktop-ui/src/ledwall_ui.rs`: "Custom wiring" checkbox, New run, Reverse, Clear, Delete run, Port field on the Data and Power layers; drag across panels adds them in order to the selected run (a new run if none is selected); Alt-drag or Alt-click removes; Shift-click adds one panel. One undoable edit per gesture.
- `apps/desktop-ui/src/i18n_en.rs`, `docs/design/ledwalltool-parity-matrix-2026-12-20.md` (rows 26).

## Decisions
- A panel belongs to one run: adding it to a run takes it off any other. Runs left empty by Alt-removal are dropped unless selected.
- Planner is unchanged; it already honoured `custom`. Panels left in no run are reported by the existing check ("N enabled panel(s) are in no run").
- Power "Port" does not apply; the field shows on Data only.

## Checks
- VERIFIED (Linux): `cargo test -p cablepath-ledwall --features import --lib wiring_edit` 2 passed (copy equals auto plan, move, port pin, remove, delete, end custom, power copy); desktop-ui `i18n` 7 and `ledwall_ui` 7 passed; wasm release build; Chromium run against the real core: Custom copy, New run + drag, port pin 1-P6 to 1-P3 shown in the Data table, Reverse, Alt-click remove, Delete run (checks panel then reports the unrouted panels), Power custom, back to auto.
- NOT RUN: Tauri window, Windows, macOS, comparison with the Swift app, touch input, workspace clippy, full desktop-ui suite, right-click "Move run to processor".
- Screenshots: project files `ledwall-rebuild/slice4d`.

## Known issues / remaining
- Right-click "Move run to processor", Add menu, status bar, distro strip, Split Wall presets.
- Next step: Add menu and status bar.

## Storage & Cleanup Report
- Disk space before session: 17 GB used of 252 GB (start of the LED wall work); after: 19 GB used, 51 GB available as reported by df.
- Storage recovered: none (no cleanup run).
- Build artifacts removed: none.
- Remaining oversized directories: `target/debug` 8.3 GB (over the 5 GB flag).
- Cleanup actions intentionally skipped: `cargo clean` (not justified, would cost rebuild time).
- Recommended maintenance: remove `target/debug/incremental` and old test binaries if disk gets tight.
