# Handoff: interface rework, PR 1 (shell and Cable Path)

- Owner: Claude (project thread "Rework StageBay UI with design skills")
- Date: 2026-12-22
- Request: Mubeen, "UI looks like AI trash", with the skills ui-ux-pro-max and frontend-design
- Status: PARTIALLY VERIFIED (browser and the real window on Linux; Windows and macOS NOT RUN)

## Scope
The frame around every page, and the Cable Path drawing page. Other pages take the new type, colours and panels but keep their old content; they are the next PRs.

## Decisions
- One top bar (menus, project, drawing, saved state, panel toggles) instead of a menu bar, a title bar and a ribbon.
- Tools are a 38 px rail on the left of the drawing. A tool's own controls (Terminer, Annuler) take the bar under the drawing, so they stay visible at 1200 px.
- That bar shows the selected cable's length where an editor shows the timecode. Blue is kept for the selection and for lengths. NON RÉSOLU stays red and bold.
- Parts that do not exist yet are no longer drawn on this page (measure and annotate buttons, integration chips, disabled Connector and Path fields, export options, donut).
- Inspector: folding sections (Longueur, Câble, Feuille de tirage, Trace de calcul, Formule).
- The explorer shows only on pages that list drawings or cables.
- Fichier menu: open, replace and close a drawing, close the project.
- Font: Source Sans 3 replaces Open Sans (see `docs/third-party/source-sans-3.md`). Standard text is 13 px, was 12.
- The new Audio workspace shared the class name `.strip` with the calculation strip, which flattened the faders. Its rules are now scoped to `.strips > .strip`. No other Audio change.

## Files
`apps/desktop-ui/src/{app,components,details,i18n_en,menu_ui,plan,shell,takeoff,typography,workspace,workspace_state}.rs`, `style.css`, `fonts/`, `tests/{render,i18n,layout_prefs}.rs`, `scripts/e2e/run1.py`, `docs/third-party/`.

## Checks
| Check | Result |
|---|---|
| `cargo test --workspace` (without the Tauri crate) | 1295 passed, 0 failed |
| Interface tests again after the last style edits | 294 passed, 0 failed |
| clippy `-D warnings`, workspace and wasm/tauri; `cargo fmt --check` | VERIFIED |
| Real Tauri window on Linux: create a project, import the synthetic DXF, trace 3 cables, menu, zoom, Terminer visible at 1200 x 800 | VERIFIED |
| Browser at 1600, 1366, 1200, 1000 px, French; 1600 px, English | VERIFIED by screenshot |
| `scripts/e2e/run1.py` after its edit | NOT RUN (the same steps ran from a scratch script) |
| Windows, macOS, a real client DWG | NOT RUN |

Tests that described the removed parts were changed to the new layout. No test was skipped.

## Skills
- frontend-design: loaded and followed.
- ui-ux-pro-max: its instructions loaded and its checklist was followed. Its searchable database is not installed in the cloud session, so it was not used.

## Known issues
- Under about 860 px of drawing width the line key is hidden, so that it does not cover the drawing.
- Project, Settings, Livraison and the empty pages still have their old structure.

## Next step
PR 2: Project and Livraison pages, then Settings and the empty pages. Check this PR on the Windows PC.
