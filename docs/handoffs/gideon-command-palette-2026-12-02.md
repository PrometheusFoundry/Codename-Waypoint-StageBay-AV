# Handoff: command palette (revamp stage 11a, spec §11)

- Owner: GIDEON (cloud session)
- Date: 2026-12-02 (work done 2026-12-01)
- Status: VERIFIED in the cloud (tests, clippy, wasm32, real Tauri window on Linux, synthetic data). Windows NOT RUN.
- Objective: spec §11, a global Ctrl+K command palette with search, keyboard navigation, recent commands, context-aware commands, descriptions and a shortcut reference.

## Verified accomplishments
- **`apps/desktop-ui/src/palette.rs` (new):**
  - Catalogue of 21 commands. It covers every §11 command (new route, measure, assign cable, duplicate, split, merge, find route/cable, open takeoff, import drawing, import pull sheet, export schedule, validate, save), plus calibrate, fit drawing, frame selected route and section navigation.
  - Each command has a label, description, group, its existing shortcut, and English/French keywords.
  - `availability(id, ctx)` returns `Err(reason)` when a command cannot run, and the palette shows that reason greyed out:
    - Not built yet: Measure, Duplicate, Split and Merge ("Pas encore disponible…").
    - Needs a project, a drawing, or a selection.
    - Save: "Inutile : chaque modification est déjà enregistrée". The palette never pretends to save.
  - `results(query, …)`:
    - Accent-folded word scoring. The cables of the open project are matched by id, De/À or type, and an exact cable id comes first.
    - On an empty query: recent commands first, then the commands for the selected route, then the rest, with unavailable ones last.
  - The recent list holds 5 commands, kept in the workspace signals for the session.
- **UI:**
  - Ctrl+K toggles the palette. Before, it opened the cable search, which is still available as the "Rechercher dans la liste des câbles" command.
  - "Commandes Ctrl+K" button in the sidebar quick actions.
  - Overlay is a `dialog`, with a `combobox` input and a `listbox`.
  - Keys: ↑/↓ move, Enter runs, Escape closes. Enter on an unavailable command does nothing.
  - Typing in the palette never triggers plan shortcuts.
  - "Raccourcis clavier" lists the shortcuts that work today.
- **What each item runs:**
  - Cable: a traced cable opens on the plan, framed with its details; an untraced sheet line opens in Takeoff, searched on its id.
  - Tools: Tracer and Étalonner.
  - Fit drawing: the plan clears `Workspace.fit_request`.
  - Sections: Takeoff, Validation, Rapports (export), Réglages (pull sheet import), and the rest.
  - Import drawing: the existing quick-action handler.

## Decisions
- No localStorage for recent commands. leptos does not enable web-sys `Storage`, and adding web-sys as a direct dependency was not worth it for this. Recent commands last for the session.
- Kept the existing single-key shortcuts (V Select, H Pan, R Route, E Calibrate, F Fit). Spec §11 lists V for Verify and M for Measure. Configurable shortcuts are 11b, and Measure is not built.
- The takeoff search placeholder no longer says "(Ctrl+K)".

## Files changed
- apps/desktop-ui/src/{palette.rs (new), lib.rs, shell.rs, workspace.rs, workspace_state.rs, takeoff.rs}, style.css, tests/palette.rs (new)

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: VERIFIED, 521 passed, 0 failed. New UI tests (5): catalogue and stable ids; availability reasons; ranking of commands and cables; empty-query order and recent list; rendered overlay (roles, shortcut chip, reason, empty state, hidden when closed).
- clippy `-D warnings` (workspace all targets; wasm32 `--features tauri`) and fmt: VERIFIED clean.
- Real Tauri window (release build): synthetic venue DXF, 3 traced cables.
  - Ctrl+K opens the palette with the input focused. Escape closes it.
  - Unavailable: measure, duplicate, split, merge, save.
  - "takeoff" + Enter opens Takeoff; "c-002" + Enter opens Plans with route details; "valider" opens Validation, and it is then first as recent.
  - "nouveau parcours" turns the Tracer tool on. Typing "v" in the palette leaves the tool unchanged.
  - "scinder" shows the reason, and Enter leaves the palette open.
  - Arrows move the selection. The sidebar button opens the palette. No alerts.
  - Screenshots: project files `cablepath/e2e-2026-12-01-command-palette/`.
- Windows: NOT RUN.

## Known issues
- Ctrl+S, Ctrl+Z/Y, Space-pan, Tab panel cycling and configurable shortcuts are not done (11b).
- Measure, duplicate, split and merge routes are not built.

## Next step
11b: configurable shortcuts (Settings, conflict check, saved per project or app), plus the remaining default keys where there is a real action behind them (Ctrl+Z/Y on route undo, Escape everywhere, Tab between panels).
