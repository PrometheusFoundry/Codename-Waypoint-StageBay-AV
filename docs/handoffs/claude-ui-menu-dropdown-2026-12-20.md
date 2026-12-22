# Handoff: File menu dropdown overlap — 2026-12-20
Owner: Claude. Defect from the Windows walkthrough: the File menu showed its items on top of each other and the logo. Cause: `.menu > * { position: relative }` came after `.menu-drop { position: absolute }` and won, so the dropdown sat in the flex row and its items shrank to 5 px. Fix in `style.css`: the rule now targets only `.menu > .menu-title`; `.menu-item` gets `flex: none`.
Checks: reproduced in headless Chromium with the real `style.css` and menubar markup (before: items 5 px high, position relative; after: three items 26 px apart, position absolute). `tests/menu_css.rs` guards the rule; desktop-ui render and menu_css tests pass.
NOT RUN: the installed Windows app (a Windows run should re-check the File menu), full-app screenshot.
