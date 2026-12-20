# Handoff: typography system (Résolve-style UI) — 2026-12-20
Owner: Claude (thread "Build StageBay Resolve-style UI"). Scope: four type roles as CSS tokens (menus 12, panel titles 13, tables 12, secondary 11, micro 10 px), scaled together by a Compact/Standard/Large choice; Réglages card "Typographie" (FR/EN).
Files: `apps/desktop-ui/src/typography.rs` (new), `style.css` (final override block), `shell.rs` (`data-text` on `.cc`), `sections.rs`, `lib.rs`, `i18n_en.rs`, `tests/i18n.rs`.
Checks: `cargo test -p cablepath-desktop-ui` all pass (includes PR 90's tests, previously NOT RUN); clippy `-D warnings` clean; wasm `--features tauri` check passes; fmt clean.
NOT RUN: trunk build, real window or screenshot, Windows run.
Known: the size choice is not saved across restarts (needs a backend setting like the language). Other CSS rules outside the listed roles keep their old sizes.
Next: resizable and draggable panes, then Live Mode, then per-workspace layouts.
