# Handoff: Edit menu — 2026-12-20
Owner: Claude (thread "Build StageBay Resolve-style UI"). Decision (Mubeen, card, 2026-12-20): Edit menu with the existing last-cable undo only. New "Édition" menu: "Retirer le dernier câble tracé" (the same action as the plan toolbar button, `ws_undo` in a project, `undo_plan_route` otherwise; disabled when nothing is traced) and "Rétablir (à venir)" (disabled). The app root hands the action to the menu through `Workspace::edit_undo`.
Files: `menu_ui.rs`, `workspace_state.rs`, `app.rs`, `style.css`, `i18n_en.rs`, `tests/render.rs`.
Checks: desktop-ui tests 233 passed, 0 failed; clippy -D warnings clean; wasm `--features tauri` check passes; fmt clean.
NOT RUN: a real click on the menu item in a window, Windows.
Not built: undo or redo of anything else (notes, types, route edits). A general history would change how edits are stored and needs its own design (inverse commands per edit, or snapshots through the backup mechanism). Undo history must stay out of the engine's length arithmetic. Ctrl+Z and Ctrl+Y stay with text fields.
Next: context menus on the cable list (right click: focus on plan, copy ID, remove).
