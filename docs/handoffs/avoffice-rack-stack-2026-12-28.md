# Handoff: stacked racks and rear-panel patching (2026-12-28)

- Owner: Claude (cloud session)
- Scope: AV OFFICE parity A19 and A20, data only.
- Files: `crates/rack` (stacks), `crates/library/src/gear_link.rs` (`rear_ports`,
  `patch_targets`), `apps/desktop-ui/src/rack_ui.rs`, `i18n_en.rs`,
  `crates/app-core/src/documentation.rs` (stack note in rack table titles).
- Decisions: a stack is one column (one rack directly on another). Removing a middle
  rack sets the upper one on the lower one. The rack field is optional JSON, so no
  migration. Rear patching writes the equipment document, the same patches as the Gear
  page. No stack weight (load estimates need the unapproved engineer notice).

## Checks
- `cablepath-rack`, `cablepath-library`: all tests pass; clippy clean.
- `cablepath-desktop-ui`: `rack_ip_ui`, `i18n`, `render` pass.
- `cablepath-app-core` `documentation` test passes.
- NOT RUN: real window, wasm32 build, Tauri build, clicks in the rear panel (the
  server render cannot select a placement).

## Known gaps
- The rack list CSV has no stack column. No front/rear drawings (A21).

## Next step
Per-area device lock (A2).

## Storage & Cleanup Report
- Disk before: 9.1 GB used. After: 18 GB used. Storage recovered: none.
- Build artifacts removed: none. Oversized: `target` is 8.3 GB (over the 5 GB flag, under
  the 10 GB total). Skipped: `cargo clean` (kept for the next two slices).
