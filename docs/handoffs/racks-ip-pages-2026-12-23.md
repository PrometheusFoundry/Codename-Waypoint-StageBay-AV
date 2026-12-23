# Racks and IP list pages (slice D, UI)

Owner: Claude, 2026-12-23. Scope: UI pages for the existing `rack` and `ipplan` crates (ADR-0014, parity A17, A18, A38).

## Changed
- `apps/desktop-ui/src/rack_ui.rs` Racks page: add, delete, resize racks; place a device or accessory by typed U, height, face (front, rear, full depth) and width slot; move a placement; overlap and range refusals shown from the crate; findings; unplaced count; CSV text.
- `apps/desktop-ui/src/ip_ui.rs` IP list page: networks with VLAN, one sorted address list (editing a row writes back to the equipment item for device rows), extra addresses, findings with written-reason acceptance and withdrawal, CSV text.
- `Section::Racks` (workspace Documentation) and `Section::IpList` (workspace Network), so both are reachable from the page strip.
- `ProjectCtl` carries `racks` and `ip_plan` with their save callbacks, wired to the existing `ws_set_racks` and `ws_set_ip_plan` commands. No migration, no Tauri change.
- `i18n_en.rs`: entries added; removed seven duplicate keys that were already failing `tests/i18n.rs` on main.

## Checks
- VERIFIED (cloud, Linux): `tests/rack_ip_ui.rs` (4), `i18n` (6), `render` (103), `workspace_ui` (28), `gear_ui`, `palette`, `library_ui`; `cargo fmt`; `cargo clippy --lib` clean.
- NOT RUN: the rest of the desktop-ui test binaries (disk); wasm32 build (target not installed here); `cablepath-desktop-tauri` build (gtk system libraries missing here); real window click-through on Windows or macOS.

## Not done
- Drag-and-drop placement (typed positions only), stacking racks, rear-panel editor, rack drawings (slice X).
- Rack and IP data in the show file and in exports.
- Gear list page (cases, spares, bundles): next PR.
