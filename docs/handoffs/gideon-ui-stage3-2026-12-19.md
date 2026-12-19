# Handoff: UI stage 3, workspace tabs — 2026-12-19
Spec: `docs/design/ledwalltool-ui-spec-2026-12-19.md`. A segmented tab bar (Plans, Takeoff, Bibliothèque, Rapports, Validation) sits at the top of `.main` and sets the same `Section` signal as the rail. The rail and all existing test ids are unchanged. New ids: `tab-drawings`, `tab-takeoff`, `tab-library`, `tab-reports`, `tab-validation`.
Checks: clippy `-D warnings` clean; `--features tauri` check passes. NOT RUN: desktop-ui tests (rustc crashes here), screenshots, real window.
Next: Signal flow module, first small step.
