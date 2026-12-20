# Handoff: application menu bar and header integration chips — 2026-12-20
Owner: Claude (thread "Build StageBay Resolve-style UI"). Scope (master UI prompt, sections 4 and 5): a 26 px menu bar above the sidebar and header: Fichier (Projets, Exporter, Réglages), Affichage (fold sidebar, command palette, text size x3, reset panel widths), Espace de travail (the ten workspaces), Aide (keyboard shortcuts). Every item runs something that already exists. The header gets four chips for Dante, QLab, Resolume and the audio console. They read "non configuré" with a dashed concept style: no link to any of them exists, so no chip claims a connection. The chips hide under 1500 px width.
Files: `menu_ui.rs` (new), `shell.rs` (`space_label` made pub, bar and chips mounted), `style.css`, `i18n_en.rs`, `tests/render.rs`.
Checks: desktop-ui tests 233 passed, 0 failed; clippy -D warnings clean; wasm `--features tauri` check passes; fmt clean.
NOT RUN: real window or screenshot (dropdown placement, backdrop click-away, hover-switch between menus, Escape), keyboard arrow navigation inside menus (not built), Windows.
Not built from the prompt: Edit menu (no undo/redo exists yet), real integration status (needs the integrations), context menus, saved named layouts, detachable panels, drawing tabs.
Next: undo/redo then an Edit menu, context menus on the cable list, saved named layouts.
