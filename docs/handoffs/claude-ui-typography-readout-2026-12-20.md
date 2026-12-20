# Handoff: px readouts follow the text size — 2026-12-20
Owner: Claude (thread "Continue StageBay Resolve-style UI"). Defect from the Windows walkthrough: with text size "Grand" the layout scaled but the readouts under Typographie stayed at 12/13/12/11 px. Fix: `TextSize::px(base)` gives the role size rounded to a whole pixel (compact 11/12, large 7/6, mirroring `--type-scale` in `style.css`); the readout reads the text-size signal. Standard 12/13/12/11, Compact 11/12/11/10, Large 14/15/14/13. Readouts are rounded display values; the CSS keeps the exact scale.
Checks: desktop-ui `layout_prefs` (7) and `render` (97) tests pass; fmt clean.
NOT RUN: the installed Windows app, clippy and wasm check for this PR alone (run on the stacked branch before merge by CI if enabled).
