# Handoff: save pane widths and text size — 2026-12-20
Owner: Claude (thread "Build StageBay Resolve-style UI"). Scope: sidebar width, details width and text size are saved on this computer (`<app config dir>/layout.txt`, plain `key=value` lines, same prefs helper and size cap as language and shortcuts) and restored at start. Saved 500 ms after the last change; no save before the first load finishes, so defaults never overwrite a saved layout.
Files: `desktop-ui/src/layout_prefs.rs` (new), `api.rs` (load_layout, save_layout), `app.rs` (install), `typography.rs` (from_code), `desktop-tauri/src-tauri/src/lib.rs` (two commands), `tests/layout_prefs.rs`.
Checks: desktop-ui tests 224 passed, 0 failed; clippy -D warnings clean; wasm `--features tauri` check passes; fmt clean.
NOT RUN: the Tauri backend crate (the cloud container lacks GTK/WebKit libs; the two commands mirror load_language/save_language line for line), a real restart round trip on Windows, screenshot.
Next: per-workspace layouts from the master prompt (see the thread), then saved named layouts.
