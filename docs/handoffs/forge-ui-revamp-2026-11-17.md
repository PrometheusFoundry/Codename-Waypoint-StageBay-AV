# Handoff: forge-ui-revamp, 2026-11-17

Owner: FORGE. Scope: implement docs/design/ui-revamp-2026-11-17.md in the Leptos UI. No commit, no push.

## Files changed
- apps/desktop-ui/style.css (rewritten: tokens, shell, stat strip, rail, dock, motion)
- apps/desktop-ui/src/components.rs (title bar, command bar, donut compact, dock markup, icons)
- apps/desktop-ui/src/plan.rs (icons, `.routes` group, plan fills height)
- apps/desktop-ui/src/icons.rs (new), apps/desktop-ui/src/lib.rs (`pub mod icons;`)
- tests/render.rs, index.html: unchanged (no markup change broke an assertion).

## Decisions
- Shell is a 100vh flex column (not grid): title, command bar, banner, stat strip, workspace (flex 1, min-height 0), dock. Same effect, simpler with optional rows.
- Dock is in flow; body animates grid-template-rows 0fr/1fr (240 ms open, 180 ms close), table <= 34vh.
- Status donut h2 removed (aria-label on the section keeps the text).
- Traced path draw-in: only `.routes .traced-path:last-child`, pathLength=1, skipped under reduced motion. `<For>` was tried and dropped (needs a reactive owner; broke a render test).

## Checks
- cargo test -p cablepath-desktop-ui: 49 passed. Clippy (3 variants) and fmt clean. No `style="` in src or index.html.
- Browser demo: trace.js total 87.000 m, errors []. 1600x960 drawer open: workspace bottom 860 < dock top 876, no page scroll.

## Not run / risks
- Tauri build not run in a real window; only wasm clippy for the tauri feature. Layouts below 1100 / 800 px not screenshot-checked.
- Draw-in with non-scaling-stroke and pathLength not visually verified (animation).
- No visible h2 on the donut; tab labels wrap in the 300 px inspector.

Next step: GIDEON reviews screenshots and integrates.
