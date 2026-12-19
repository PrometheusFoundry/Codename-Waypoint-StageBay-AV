# Handoff: UI stage 4, labels export sheet with preview — 2026-12-19
Owner: GIDEON (Sonnet, direct). Spec: `docs/design/ledwalltool-ui-spec-2026-12-19.md`. Scope: `label_ui.rs` adds sheet, copies and first-free-label inputs beside a first-page layout preview (SVG, geometry only). `ws_export_labels` now receives the choices. New `cablepath_labels::first_page_usage` (page count, used slots) is unit-tested. Touches only the export block (`project_ui.rs`, `app.rs`); the shell is untouched.
Checks: labels tests 5 passed; clippy `-D warnings` clean (desktop-ui, labels); `--features tauri` check passes.
NOT RUN: desktop-ui tests (rustc crashes on this PC), any screenshot or real window, printing.
Next: stages 2 and 3 (sidebar, tabs) wait for the build thread. Possible small follow-ups: select cables by selection, label templates.
