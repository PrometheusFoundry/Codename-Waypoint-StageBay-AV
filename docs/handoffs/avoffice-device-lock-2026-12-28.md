# Handoff: device and area lock (2027-01-01)

- Owner: Claude (cloud session). Scope: AV OFFICE parity A2, equipment devices.
- Files: `crates/gear` (`Item::locked`, `set_locked`, `set_area_locked`, `check_locks`),
  `crates/app-core/src/workspace.rs` (enforced on save and `.avoffice` import),
  Gear/IP/Racks pages, translations, parity status.
- Decisions: the lock is a field in the equipment document (no migration). An area is the
  device's group. It stops accidents only: anyone can unlock. Diagram box positions stay free.
- Checks: `cablepath-gear` tests, `app-core` `gear_doc`, desktop-ui `gear_ui`, `rack_ip_ui`,
  `i18n`, `render` pass. NOT RUN: real window, wasm32, Tauri build, full workspace tests.
- Known gaps: a locked device can still be moved in a rack.
- Next step: library overrides kept across projects (A40).

## Storage & Cleanup Report
- Disk before: 22 GB used. After: about the same. Storage recovered: none.
- Removed: nothing. Oversized: `target/debug/build` 12 GB (over the 5 GB and 10 GB flags).
- Skipped: `cargo clean` (a full rebuild costs more than the cloud disk it frees; 48 GB free).
- Recommended: clean `target` when the A40 work is done.
