# Handoff: interface rework (shell and Cable Path in PR 182, the plain pages in the next PR)

- Owner: Claude (project thread "Rework StageBay UI with design skills")
- Date: 2026-12-22
- Request: Mubeen, "UI looks like AI trash", with the skills ui-ux-pro-max and frontend-design
- Status: PARTIALLY VERIFIED (browser and the real window on Linux; Windows and macOS NOT RUN)

## Scope
The frame around every page, the Cable Path drawing page, then the Project, Delivery, Settings, Takeoff and Validation pages.

## Decisions
- One top bar (menus, project, drawing, saved state, panel toggles) instead of a menu bar, a title bar and a ribbon.
- Tools are a 38 px rail on the left of the drawing. A tool's own controls (Terminer, Annuler) take the bar under the drawing, so they stay visible at 1200 px.
- That bar shows the selected cable's length where an editor shows the timecode. Blue is kept for the selection and for lengths. NON RÉSOLU stays red and bold.
- Parts that do not exist yet are no longer drawn on this page (measure and annotate buttons, integration chips, disabled Connector and Path fields, export options, donut).
- Inspector: folding sections (Longueur, Câble, Feuille de tirage, Trace de calcul, Formule).
- The explorer shows only on pages that list drawings or cables.
- Project: Accueil and Projet are one page (commands, counts, facts). The mock client fields and mock pull sheet block are gone; the real pull sheet import stays in Settings.
- Delivery: export settings on the left, pull list and cables on the right. No explorer there.
- Settings: name and explanation on the left, controls on the right. The mock engine block is gone.
- Every page that needs a project shows one button that opens the project page (`NeedProject`). The LED page keeps its own text (another thread edits it).
- Fichier menu: open, replace and close a drawing, close the project.
- Font: Source Sans 3 replaces Open Sans (see `docs/third-party/source-sans-3.md`). Standard text is 13 px, was 12.
- The new Audio workspace shared the class name `.strip` with the calculation strip, which flattened the faders. Its rules are now scoped to `.strips > .strip`. No other Audio change.

## Files
`apps/desktop-ui/src/{app,components,details,i18n_en,menu_ui,plan,shell,takeoff,typography,workspace,workspace_state}.rs`, the page files (`sections`, `project_ui`, `language_ui`, `signal_ui`, `show_ui`, `cue_ui`, `live_ui`, `library_ui`, `validation_ui`, `production_ui`, `concept_ui`), `style.css`, `fonts/`, `tests/{render,i18n,layout_prefs}.rs`, `scripts/e2e/run1.py`, `docs/third-party/`.

## Checks
| Check | Result |
|---|---|
| `cargo test --workspace` (without the Tauri crate) | 1295 passed for PR 182; 1339 passed, 0 failed after the page changes and the merge with main |
| Interface tests again after the last style edits | 294 passed, 0 failed |
| clippy `-D warnings`, workspace and wasm/tauri; `cargo fmt --check` | VERIFIED |
| Real Tauri window on Linux: create a project, import the synthetic DXF, trace 3 cables, menu, zoom, Terminer visible at 1200 x 800 | VERIFIED |
| Real Tauri window on Linux after the page changes: every page opened with a project, and the button from an empty page to the project page | VERIFIED |
| Browser at 1600, 1366, 1200, 1000 px, French; 1600 px, English | VERIFIED by screenshot |
| `scripts/e2e/run1.py` after its edit | NOT RUN (the same steps ran from a scratch script) |
| Windows, macOS, a real client DWG | NOT RUN |

Tests that described the removed parts were changed to the new layout. No test was skipped.

## Skills
- frontend-design: loaded and followed.
- ui-ux-pro-max: its instructions loaded and its checklist was followed. Its searchable database is not installed in the remote environment, so it was not used.

## Known issues
- Under about 860 px of drawing width the line key is hidden, so that it does not cover the drawing.
- Audio: in the Linux app window (WebKit) the faders draw as horizontal sliders. In Chromium, the engine family WebView2 uses, they are vertical. For the Audio thread.
- Production, System design, Library and the LED, media server, network and documentation pages take the new style but were not reorganised; other threads work on several of them.

## Next step
Check this PR on the Windows PC, with a real client DWG. Then reorganise Production, System design and Library.
