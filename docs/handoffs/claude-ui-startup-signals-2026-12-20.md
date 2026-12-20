# Handoff: startup hang from disposed global signals (2026-12-20)

Owner: Claude (thread "Build StageBay Resolve-style UI"). Scope: `apps/desktop-ui`.

## Cause (PARTIALLY VERIFIED)
`typography::SIGNAL` and `i18n::REVISION` were `thread_local` `RwSignal`s created on first use. The desktop build's first use of the text-size signal is inside the `Effect` in `layout_prefs::install` (PR 96). Leptos disposes what an Effect created when it re-runs, so the next read or write hit a disposed signal and panicked ("unreachable" in the wasm). Reproduced the panic with the same pattern in a scratch native test (csr feature, tokio executor): "tried to access a reactive value ... already disposed". NOT confirmed in the real window.

## Fix
Both globals are now owner-free `ArcRwSignal`s; `signal()` / `revision()` return `RwSignal::from(arc.clone())`. Regression tests: `tests/shared_signals.rs` (first use inside an owner, owner cleaned up, later read/write works).

## Checks
VERIFIED (cloud): 235 tests, clippy -D warnings, wasm tauri check, fmt. NOT RUN: real Tauri window, Windows. No other `thread_local` signals exist in desktop-ui (grep).
