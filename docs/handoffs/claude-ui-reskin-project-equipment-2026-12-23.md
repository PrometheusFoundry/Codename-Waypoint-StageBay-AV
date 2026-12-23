# Handoff: project start panel and equipment page

- Owner: Claude
- Date: 2026-12-23
- Follows: `claude-ui-reskin-pages-2026-12-23.md`
- Status: PARTIALLY VERIFIED (real window on Linux; Windows and macOS NOT RUN)

## Scope
- **Project:** one start panel: the open project, New, Open, Close, the recent projects and the drawing. Totals are on the right. A typed path is behind "Par chemin".
- **Equipment and patch:** the device on top, the patch list below as a table. A new patch is a row under the table. One form adds an empty device or a library model. The patch list is exported to the project's `exports` folder instead of shown as text to copy.
- **Equipment types, Inventory:** explanations behind the question mark; an empty list shows its message only.

## Also fixed
- With a project open, "Nouveau projet" and "Ouvrir" used the path of that project instead of asking for a file.
- After a patch, the lists looked empty but kept the old ports, so a second click patched them again.
- Seven English texts were in the catalogue twice after two merges, so `i18n.rs` failed on main. "Objectif" is "Lens".

## Decisions
- Recent projects are kept in the existing last project file, one path a line, eight at most. The first line is still the last project, so files of earlier versions work, and an earlier version still reads this one.
- `ws_export_gear_patch` is a new command. `route_count` of its result is the number of patches. An empty list is refused and a file is never replaced.
- "Retirer le dernier câble" is no longer on the project page; it is in the "Édition" menu.

## Files
`apps/desktop-ui/style.css`, `apps/desktop-ui/src/{shell,app,api,last_project,project_ui,sections,gear_ui,equipment_ui,stock_ui,i18n_en}.rs`, `apps/desktop-tauri/src-tauri/src/lib.rs`, `crates/app-core/src/workspace.rs`, tests, `scripts/e2e/run{1,2,3}.py` (adapted, NOT RUN)

## Checks
| Check | Result |
|---|---|
| `cargo test --workspace` (desktop crate included) | 1611 passed, 0 failed |
| clippy `-D warnings`, fmt | VERIFIED |
| Real window on Linux: three projects created and one reopened from the recent list; devices, modules, block patch, single patch, removal and CSV export | VERIFIED |
| The system file window behind New and Open, Windows, macOS | NOT RUN |

## Skills
frontend-design and ui-ux-pro-max. The ui-ux-pro-max search database is not installed in the cloud session.

## Next step
Video and LED, Audio, Network, then the media server colours. The Lighting page waits until its first version is merged.
