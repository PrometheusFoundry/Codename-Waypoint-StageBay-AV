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

## Gear list (second PR)
- `crates/gearlist` (pure): cases with per-case equipment lines (device by id or free text, one case per device), stated case weights (never invented), cable bundles (colour, stated length, count), spare percentage rounded up, merged list counted from the equipment, findings (device gone, in two cases, in no case, weight missing), CSV with formula guard. 7 tests.
- Migration 36 `gear_list_project`, `ProjectStore::save_gear_list/load_gear_list`, `Workspace::set_gear_list`, `WorkspaceStateDto.gear_list`, Tauri `ws_set_gear_list`.
- `apps/desktop-ui/src/gearlist_ui.rs` page under Documentation. No deliveries, no logistics (ADR-0014).
- Checks: gearlist 7, app-core gear_list_doc, project-store suite, desktop-ui gearlist_ui (3), i18n, workspace_ui, gear_ui, lighting_ui, rack_ip_ui pass.
- FAILING ON MAIN, not from this change: `render::no_inline_style_attribute_is_written_by_markup_literals` flags `diagram_ui.rs` (PR 245).
- NOT RUN: Tauri crate build (no gtk in the cloud box), wasm32, click-through on Windows or macOS.
- Left: ranges like `1-20` for case numbering, LED tile cases, rack-as-case link, bundle path length from the takeoff, per-case labels, locks per area, gear list in the show file and PDF export.

## Slice D leftovers (PR 251 and follow-up)
- Gear list: case ranges (`1-20`, `1,3,5-7`, colon read as "to", UNVERIFIED against the manual), a rack of the rack planner becomes a case (refresh keeps the stated weight), LED tile cases from a wall with a stated tiles-per-case number.
- Racks page: placements drag onto rack units (front or rear column); an overlap or out-of-range drop is refused with the crate's message. `rack_ui::drop_move` is tested; the browser drag itself is NOT RUN (no browser or wasm target in the cloud box).
- Documentation PDF: `export::docs_pdf` (generic titled tables), `app-core::documentation` builds the rack, IP and gear list tables and their findings, `ws_export_documentation` writes `<project>-documentation-<stamp>.pdf`. Button on the Gear list page.
- Show file: `sf_publish_documentation` writes index records (kinds `rack`, `ip_network`, `gear_case`, ids `doc-rack-*`, `doc-ipnet-*`, `doc-case-*`, `source_ref` `racks:`, `ip_plan:`, `gear_list:`), no new revision when unchanged, tombstones records whose source is gone, needs a Master Show File. Owner is Master (no department) for now. Tauri `ws_publish_documentation`.
- Checks: gearlist 11, export docs_pdf 4, app-core documentation 2, gear_list_doc, desktop-ui gearlist_ui (4), rack_ip_ui (6), i18n, workspace_ui. `cargo check --lib` passes with and without the `tauri` feature.
- VERIFIED: `cargo check -p cablepath-desktop-tauri` passes after installing libwebkit2gtk-4.1-dev, libgtk-3-dev, libsoup-3.0-dev, librsvg2-dev (apt works in the cloud box) and an empty `apps/desktop-ui/dist`.
- NOT RUN: wasm32 build, browser drag, Windows or macOS click-through, PDF opened in a viewer.
- Left: department owner choice for published records, publishing automatically on save, impact rules between racks and other departments, rack drawings (front and rear views) in the PDF, patching from the rear view.
