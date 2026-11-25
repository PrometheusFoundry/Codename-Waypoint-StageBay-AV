# Handoff: edit a traced route (revamp stage 6b)

- Owner: GIDEON (cloud session)
- Date: 2026-11-25
- Status: VERIFIED in the cloud (tests, clippy, wasm32, real Tauri window on Linux). Windows NOT RUN.
- Objective: spec §6, a traced route can be corrected (move, insert or delete points) without deleting and re-tracing it.

## Verified accomplishments
- Core: `PlanSession::retrace(route_id, picks)` re-traces a route in place. It keeps the id, its place in the list, the cable type and the notes, and re-measures from the new picks. On error (unknown snap, fewer than 2 points, unknown route) nothing changes.
- `ProjectWorkspace::edit_route` saves the edit through the usual transactional `commit()`. No schema change: picks are stored in `traced_picks` as before.
- `TracedPathDto.picks` (serde default) sends each route's picks to the UI so an edit starts from the saved points.
- Tauri: `ws_edit_route(routeId, picks)`.
- UI:
  - "Modifier le tracé" in the route details (project open, route traced on the open drawing). It loads the picks in the Parcours tool, with a banner and "Annuler la modification".
  - Parcours tool, for new and edited routes: a handle on every pick.
    - Drag moves it, onto the nearest visible snap point within 10 px, else a free point (Shift keeps the leg orthogonal).
    - A click puts the insertion cursor after that point (amber handle); new clicks insert there.
    - Alt+click deletes the point.
    - Backspace / "Retirer" removes the point before the cursor (the last one by default).
  - Leaving the Parcours tool (Escape, another tool) ends the edit, so a later trace never rewrites the edited route.
- `pick_edit` module: pure list operations (cursor, insert, remove, replace, nearest snap), unit-tested.

## Decisions
- Edits are not versioned separately: the project keeps the current picks, like notes and cable type. Takeoff revision freezing (immutable revisions) is still the place where history is kept; not built yet.
- The browser demo build (no project) has no edit: there is nothing to save to.

## Files changed
crates/app-core/src/{plan,workspace}.rs, crates/app-core/tests/route_editing.rs (new), crates/app-dto/src/lib.rs, apps/desktop-tauri/src-tauri/src/lib.rs, apps/desktop-ui/src/{api,app,details,lib,pick_edit (new),plan,plan_demo,project_ui,workspace,workspace_state}.rs, style.css, tests/{pick_edit (new),render,workspace_ui}.rs.

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: VERIFIED, 412 passed, 0 failed (+8: app-core edit/keep type and notes/bad edit/reopen; pick_edit x5; handles render; edit button and banner; `ws_edit_route` args).
- `cargo clippy --workspace --all-targets -D warnings`, fmt, wasm32 clippy (`--features tauri`): VERIFIED clean.
- Real Tauri window (Xvfb + tauri-driver, scratch synthetic arc DXF, not committed): traced C-001 `21' 3 15/16"↑`; "Modifier le tracé" loaded 3 handles; drag moved the end point; click + canvas click inserted a point (4 handles); Alt+click deleted it (3); insert again and Terminer: still one row, C-001, `33' 8 1/2"↑`, no alerts; Escape during an edit removed the banner; reopen restored C-001 at `33' 8 1/2"↑`. Screenshots: project files `cablepath/e2e-2026-11-25-route-edit/`.
- Windows: NOT RUN (the PC thread owns Windows runs).

## Next actions
Shared segments (one tray run used by several cables), then the cable library (§8), pull-sheet reconciliation, validation, persistence/recovery, palette.
