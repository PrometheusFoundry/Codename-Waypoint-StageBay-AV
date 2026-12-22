# Handoff: equipment library and staged import (slice 3)

Owner: audit thread (cloud, Sonnet 5.5). Date: 2026-12-22. Status: PARTIALLY VERIFIED.

- **Scope:** new `crates/equipment`; migration 27 and `equipment.rs` in `crates/project-store`; tests; ADR-0013 update. No UI, no app-core command, no desktop shell change.
- **Migration number:** 27. Main was at 26; no open PR existed when checked (2026-12-22 ~14:50 ET). If another PR (for example Audio/Gear 179) takes 27 first, renumber this one; the rewind tests (`changes.rs`, `showfile.rs`, `showfile_departments.rs`) drop the new tables and must be kept in step.
- **Existing tests edited:** three rewind tests now also drop the migration 27 tables (same pattern earlier migrations used). No other existing test changed.
- **Checks (Linux cloud):** `cargo test -p cablepath-equipment -p cablepath-project-store` all pass (equipment 6, new store tests 6, rest unchanged); `cargo test -p cablepath-app-core` passes; clippy clean on both crates. Not run: whole-workspace build, desktop-ui and Tauri crates, Windows, macOS, real GDTF or MVR files.
- **Behaviour proven by tests:** staging writes nothing; undecided rows block apply; unchanged rows are skipped; a change adds revision 2 and keeps revision 1; a stale stage is refused with nothing written and stays staged; discard writes nothing; revisions cannot be updated or deleted through SQL; data survives reopen.
- **Next step:** app-core commands (read file, stage, list staged, decide, apply) behind the existing project session, then a review screen; MVR items joined to equipment types; confirm MVR units and matrix convention before positions are used.
