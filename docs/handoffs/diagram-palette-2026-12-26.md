# Diagram equipment palette (2026-12-26)

Owner: Claude (thread session). Scope: patch diagram on the Gear page gets a side palette of all library devices and imported fixture types, grouped by department, searchable, dragged onto the grid.

## Files changed
- `crates/library/src/diagram.rs`: `with_pinned` (devices dropped by hand join their diagram without a wire; an empty MASTER canvas when there is none).
- `crates/library/src/tests.rs`: 2 tests for `with_pinned`.
- `crates/app-core/src/workspace.rs`: diagram export uses `with_pinned` (placed devices appear in SVG/PDF).
- `apps/desktop-ui/src/gear_catalog.rs`: `DEPARTMENTS`, `dept_of`, `dept_label`, `grouped`.
- `apps/desktop-ui/src/diagram_palette.rs` (new), `diagram_ui.rs`, `gear_ui.rs`, `diagram.css` (new), `index.html`, `Cargo.toml` (web-sys `DataTransfer`, `DragEvent`), `i18n_en.rs`, tests in `tests/gear_ui.rs`.

## Decisions
- HTML5 drag and drop (the Tauri window has `dragDropEnabled: false`, so the events reach the page). A "Placer" button puts a device on the next free grid cell for keyboard use.
- One drop = one save: the device is added (fresh id, ports from the library) and pinned in the shown diagram in the same gear update.
- No rigging department: the library holds no rigging hardware, only the calculator.
- GearConnect was not consulted or copied; only StageBay's own library and project imports are listed.

## Checks
- `cargo test -p cablepath-library`: pinned tests pass. VERIFIED.
- `cargo test -p cablepath-desktop-ui --test gear_ui --test gear_catalog --test i18n --test render`: all pass (render 105). VERIFIED.
- `cargo check -p cablepath-app-core --tests`: clean. VERIFIED.
- wasm build, real drag in a browser or Tauri window, Windows: NOT RUN.

## Known issues / remaining
- Palette lists models from the AV OFFICE catalogue and generic templates; the video device library crate was not merged into the list (it is not a separate source on main).
- Drop does not yet snap to other devices or support dragging a placed device back to the palette to delete it.

## Next step
Run the wasm build and a Playwright drag from a palette row onto the grid, then a Windows click-through.

## Storage & Cleanup Report
- Disk space before session: 60G free (9.1G used). After: 48G free (22G used).
- Storage recovered: none; `target/` is 13G (cloud build, below the 5 GB per-directory flag? NO: over 5 GB, under 10 GB total flag not applicable to a cloud checkout; UNVERIFIED).
- Build artifacts removed: none.
- Remaining oversized directories: `target/` 13G.
- Skipped: `cargo clean` (would cost a long rebuild, container is ephemeral).
- Recommended: none on the PC; this was a cloud session with no installed build.
