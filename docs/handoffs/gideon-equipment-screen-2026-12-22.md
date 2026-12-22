# Handoff: equipment library screen and GDTF import commands

- Owner: GIDEON (lead session), 2026-12-22
- Scope: app-core methods, DTOs, Tauri commands and a review page on top of the staged equipment import (ADR-0013, migration 27). No new migration.

## Files changed
- `crates/app-dto/src/equipment.rs` (new): `EquipmentTypeDto`, `StagedEquipmentRowDto`, `StagedEquipmentImportDto`, `EquipmentApplyDto`.
- `crates/app-core/src/equipment.rs` (new): `equipment_library`, `equipment_history`, `stage_gdtf`, `pending_equipment_import`, `decide_equipment_row`, `decide_equipment_all`, `apply_equipment_import`, `discard_equipment_import`. French error messages.
- `crates/project-store/src/equipment.rs`: `pending_equipment_batch` (newest batch still waiting, so a review survives a restart).
- `apps/desktop-tauri/src-tauri/src/lib.rs`: commands `ws_equipment_library|stage|pending|decide|apply|discard`; file dialog kind `gdtf`.
- `apps/desktop-ui`: `equipment_ui.rs` (page: library list fills the page, import and review card on the right), `api.rs` wrappers, new `Section::Equipment` under the Project workspace, English strings.

## Behaviour
- Choosing a `.gdtf` copies the original into the project, reads it as data, stages one row (add, changed or unchanged). The library is not touched.
- Each add or changed row must be accepted or skipped; "Appliquer" stays disabled until none is pending. Apply is one transaction; a library that moved since staging refuses the apply and writes nothing.
- A missing weight stays "inconnu". Nothing is deleted; a change adds a revision.
- Shared files touched minimally: one enum variant, one tab label, one render arm. `style.css` and the shell layout were not edited; the page uses the existing `page flush`, `split`, `card`, `chip` classes.

## Checks (this session, Linux cloud)
- `cargo test -p cablepath-app-core --test equipment_import`: 2 pass.
- `cargo test -p cablepath-desktop-ui --test equipment_ui --test i18n --test workspace_ui`: pass (5 new UI tests, i18n scan).
- `cargo check -p cablepath-desktop-ui`: clean.
- `cargo check -p cablepath-desktop-tauri`: BLOCKED here (gtk system libraries missing), so the six new commands were reviewed by eye only.

## NOT RUN / UNVERIFIED
- The page in a real Tauri window, the native file dialog, Windows, macOS (nothing run on them).
- Wasm build and a browser walkthrough of the page.
- Any real `.gdtf` file (only the invented ones in `crates/gdtf/tests/fixtures`).
- Linking MVR fixtures to equipment types, MVR export, `.qxf` reader.

## Next step
Run the page in the Tauri window on the PC with the synthetic files, then join MVR items to equipment types.
