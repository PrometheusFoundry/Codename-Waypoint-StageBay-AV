# Handoff: Windows and macOS stage (GIDEON, 2026-12-19)

Scope: see docs/platforms.md. Files: .github/workflows/ci.yml, tauri.macos.conf.json, .gitattributes, archive.rs (publish_new_file), workspace.rs, keymap.rs and UI placeholders, style.css, docs.
Checks: fmt, workspace tests, native clippy, wasm clippy clean on Linux after merging main (conflict in apps/desktop-ui/src/api.rs re-export list: kept ws_create_archive and ws_export_pull_list). CI on Windows/macOS: NOT RUN until pushed.
Next: read the CI results and fix Windows test paths.
