# Handoff: reskin of takeoff, Delivery, Library, Validation and Settings

- Owner: Claude
- Date: 2026-12-23
- Follows: `claude-ui-shared-styles-2026-12-23.md`
- Status: PARTIALLY VERIFIED (real window on Linux; Windows and macOS NOT RUN)

## Scope
First pages of the reskin planned in `docs/design/design-system-2026-12-23.md`. No calculation, storage or command changed.

- **Takeoff:** one tool bar. The pull sheet comparison is one line that opens. The actions on ticked cables are under the table, and appear only when a cable is ticked or an export result is there to read. While cables are ticked, the open cable keeps a bar and no fill, so a filled row is a ticked row. Titles of number columns line up with their numbers.
- **Delivery:** explanations are behind a question mark. "NON RÉSOLU" in the Requis column is red (it was plain text). The warning that label sheets are not verified on paper stays in view.
- **Library:** one blue button on the page, the one that saves.
- **Validation:** the filter, the counts and the help are one bar.
- **Settings:** five groups on the left, one shown at a time. "Raccourcis clavier" in the Aide menu and the pull sheet import command open their group.
- **Production:** already matched the plan, not changed.

## Decisions
- `components::Help` is the shared question mark (a native `details`, so it works from the keyboard).
- The settings group is kept in `WorkspaceState.settings_tab`, because pages are rebuilt on each save. All cards stay in the page and are hidden with a class.
- `scripts/e2e/run2.py` and `run3.py` click the settings group first. These two scripts were NOT RUN; they still look for menu names from before the interface rework.

## Files
`apps/desktop-ui/style.css`, `apps/desktop-ui/src/{sections,takeoff,validation_ui,pull_ui,project_ui,library_ui,backups_ui,components,menu_ui,shell,workspace_state,i18n_en}.rs`, `apps/desktop-ui/tests/{render,validation_takeoff}.rs`

## Checks
| Check | Result |
|---|---|
| `cargo test --workspace` (desktop crate included) | 1593 passed, 0 failed |
| clippy `-D warnings`, fmt | VERIFIED |
| Real window on Linux, 1600 and 1180 px: three cables traced, types assigned from the new bar, every page and settings group opened | VERIFIED |
| Windows, macOS, a real client drawing | NOT RUN |

## Skills
frontend-design and ui-ux-pro-max. The ui-ux-pro-max search database is not installed in the cloud session.

## Next step
Project, Equipment, Video and LED, Audio, Media server and Network, each when the open work on it is merged.
