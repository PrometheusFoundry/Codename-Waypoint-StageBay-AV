# Handoff: library overrides (2027-01-01)

- Owner: Claude (cloud session). Scope: AV OFFICE parity A40.
- Files: `crates/library/src/overrides.rs`, `gear_link.rs`, `app-core/src/prefs.rs`, two Tauri
  commands, `library_fix_ui.rs` on the Gear page.
- Decisions: stored in `library-overrides.json` in the app config folder, never in a project.
  Only maker, name, height and weight are replaced; the model's source says it was corrected.
  An unreadable file is never overwritten. Devices already placed keep their stored name and
  ports.
- Checks: library tests, app-core `library_overrides`, desktop-ui `gear_ui`, `i18n`, `render`
  pass; `cargo check` of the Tauri crate and of the UI for wasm32 pass; clippy clean for
  library and app-core. NOT RUN: real window, full workspace tests, Windows build.
- Known gaps: pull-sheet intake reads the model list once, so a correction reaches it after a
  restart. No port editing or user-added models. A corrupt file is reported only as missing
  corrections, with the reason shown when saving.
- Next step: Windows check of the three AV OFFICE pieces (racks, lock, corrections).

## Storage & Cleanup Report
- Disk before: 22 GB used. After: 22 GB used. Storage recovered: none.
- Removed: the empty `apps/desktop-ui/dist` created for the compile check.
- Oversized: `target` (over 10 GB in cloud). Skipped: `cargo clean`; the cloud disk is
  discarded with the session and 48 GB are free.
