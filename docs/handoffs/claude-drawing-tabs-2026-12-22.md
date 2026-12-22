# Handoff: drawing tabs in the Cable Path viewer

- Owner: Claude (thread "Redesign StageBay UI with Opus 5.6"). No other agent took part.
- Date: 2026-12-22. Status: PARTIALLY VERIFIED (Linux window; Windows and macOS NOT RUN).

## Scope
ADR-0011 stage C on the commands from PRs 152, 161 and 168.
- Tab strip over the viewer (`src/drawing_tabs.rs`): open a drawing, add one (+), remove a closed one that has no cable or shared run, after a confirmation.
- "Plan" column in the cable list (sortable, searchable), shown when the project has several drawings. The explorer lists them too.
- `UnrestoredRouteDto` gains `drawing_source_id`, so the screen can tell a cable on a closed drawing from one that failed to trace.

## Decisions
- "Ouvrir un DWG ou DXF" now adds a tab when the project already has a drawing. Before, it replaced the drawing and retraced its cables. That is now a separate button, "Remplacer le plan ouvert".
- Cables of closed drawings show "sur un autre plan" and are counted in one notice, not listed as failures.
- Changing drawing cancels a trace, an edit or a calibration in progress.
- ADR-0011 is still marked PROPOSED in its header, although its core was merged.

## Checks and outcomes
- VERIFIED: tests of desktop-ui, app-core, app-dto and desktop-tauri; clippy `-D warnings` on them; fmt.
- VERIFIED in the real Linux window (synthetic DWG and DXF): add a second drawing, trace on both, switch and get the same length back, switch during a trace, remove an empty drawing, 1200 px wide without overflow.
- NOT RUN: Windows, macOS, real client drawings, "Remplacer le plan ouvert" from the window, tests of other crates.

## Known issues
- Only the open drawing's cables have lengths. Totals, the pull list and exports leave the others unresolved, so a project with cables on two drawings has no complete export yet. That needs a core change (project-wide takeoff).
- Switching reads the drawing again, so a large DWG takes as long as the first time.
- Tabs cannot be reordered or hidden, and there is no keyboard shortcut for them.

## Next step
Project-wide takeoff: resolve the cables of closed drawings in app-core without opening them.
