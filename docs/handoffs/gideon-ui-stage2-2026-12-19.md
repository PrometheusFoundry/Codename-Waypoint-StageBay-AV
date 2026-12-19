# Handoff: UI stage 2, sidebar object lists — 2026-12-19
Owner: GIDEON (Sonnet, direct). Spec: `docs/design/ledwalltool-ui-spec-2026-12-19.md`. Scope: `sidebar_objects.rs` adds "Plans" and "Câbles" lists with counts to the left sidebar (under the nav, hidden when the sidebar folds). A cable row opens the cable on the plan, framed (`focus`). Rows show a resolved/unresolved dot. The icon rail, all `rail-*` and other existing test ids are unchanged; new ids: `sb-objects`, `obj-drawing`, `obj-cable`, `obj-cable-count`.
Coordination: the coordinator told the build thread about this shell change. The build thread has NOT confirmed it.
Checks: clippy `-D warnings` clean; `--features tauri` check passes.
NOT RUN: desktop-ui tests (rustc crashes on this PC), screenshots, real window.
Next: stage 3 (workspace tabs).
