# Handoff: UI stage 1 (LED Wall Tool layout) — 2026-12-19
Owner: GIDEON (Sonnet, direct). Spec: `docs/design/ledwalltool-ui-spec-2026-12-19.md`. Scope: a "Résumé" block of label/value rows in the cable inspector (De, À, Type de câble, Connecteur, Notes; dash when empty), the `.kv` row style, and an "n non résolu(s)" count in the status bar (a count only, no length). Segmented controls already exist (`.seg-control`), so none were added.
Checks: clippy `-D warnings` clean; `cargo check --features tauri` passes.
NOT RUN: desktop-ui tests (rustc crashes on this PC), any screenshot or real window. No new render test was added because it could not be run.
Next: stages 2 and 3 (sidebar, tabs) wait for the build thread, which owns the shell.
