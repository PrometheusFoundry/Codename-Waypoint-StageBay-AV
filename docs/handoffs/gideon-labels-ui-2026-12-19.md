# Handoff: labels in the app (stage 3c) — 2026-12-19
Owner: GIDEON (Sonnet, direct). Scope: `ProjectWorkspace::export_labels` (all cables or a selection, Avery sheet, copies, start slot) writes `<project>/exports/<name>-etiquettes-<stamp>.pdf`; Tauri command `ws_export_labels`; API wrapper; an "Étiquettes de câble (PDF)" block in the export panel (fixed Avery 5160, 1 copy, all cables). `export_selection` now shares a `selection_snapshot` helper (behaviour unchanged, its test passes).
Checks: app-core `takeoff_bulk` 4 passed (incl. new labels test); clippy `-D warnings` clean on app-core and desktop-ui; desktop-ui `--features tauri` check passes; Tauri crate `cargo check` passes with a temporary empty `dist`.
NOT RUN: desktop-ui tests (rustc crashes on this PC), the real Tauri window, printing a sheet (Avery sizes UNVERIFIED), a PDF viewer check.
Next (3d): sheet choice, copies, start slot and selection controls in the UI; label templates.
