# Handoff: English as the default language (2026-12-24)

Owner: Claude (cloud session). Scope: first-launch interface language, export language, report and label defaults.

## Changes
- `Lang` (desktop-ui) defaults to English in the shipped wasm app; `ExportLang`, showfile report `Lang` and ledwall label `Lang` default to English; Tauri `EXPORT_LANG` starts English; `index.html` lang="en".
- Language pickers list English first. Settings help text updated (key and catalog).
- Saved choices (`language.txt`, `export-language.txt`) are still read and win; nothing is rewritten.
- Native (test) builds of desktop-ui start in French (`i18n::STARTUP`) because the render tests assert French source texts; the shipped wasm build starts in English. This split is not exercised by any test of the real startup.
- Core-crate tests that read French export text now pin `set_export_lang(Fr)`.

## Checks
- `cargo test --workspace` excluding desktop-ui and desktop-tauri: pass.
- All desktop-ui test files run one by one: pass.
- `cargo check -p cablepath-desktop-ui --target wasm32-unknown-unknown --features tauri`: pass.
- desktop-tauri: NOT RUN (needs gtk/webkit system libraries); the change there is two lines. English first-launch window, real XLSX/PDF viewer: NOT RUN.
- `cargo fmt --check` still reports pre-existing diffs in `media_cue_ui.rs` and `show_run.rs` (not touched).

## Known gaps
- Core `AppError` strings, `ExportError` Display and workspace load notices are still French; core validation sentences stay French by design (acceptances are stored against them) and are mapped for display.
- Sample/seed text in fixtures and the French-keyed source strings are unchanged.

## Storage & Cleanup Report
- Disk before: about 58 GB used, `target` 59 GB (already over the 10 GB flag).
- Disk after: 13 GB used. The allowance filled twice during desktop-ui test linking.
- Removed: `target/debug/incremental`, `target/debug/.fingerprint`, `target/debug/deps` and test binaries (generated, rebuildable). No source or fixtures touched.
- Remaining oversized directories: none flagged after cleanup.
- Recommended: build desktop-ui tests with `CARGO_PROFILE_DEV_DEBUG=0` and delete each test binary after running.
