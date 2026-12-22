# Handoff: Production, System design, Library and Cues pages

- Owner: Claude (project thread "Rework StageBay UI with design skills")
- Date: 2026-12-22
- Follows: `claude-ui-shell-rework-2026-12-22.md` (PRs 182 and 187, merged)
- Status: PARTIALLY VERIFIED (real window on Linux; Windows and macOS NOT RUN)

## Decisions
- One layout for the four pages (`.split`): the list fills the page, the panel on the right holds what acts on it. A new link, device, limit or cue is typed in the row under the table, in the table's own columns.
- Cues: large GO with the name of the cue it will start, Panique apart on the right, a table with state, armed box and order. Only the fields that the chosen cue type uses are offered. Outputs, levels and the lighting patch are on the right. The OSC address field shared the test id `cue-osc` with the OSC switch; it is now `cue-address`.
- System design: links as a table with device names, devices and length limits on the right. The same editor was also in Settings; it is only here now.
- Library: a click on a row opens the type on the right, with Dupliquer and Archiver. Import and export are there when no type is open; the import review is above the table.
- Production: tabs in the page bar, show facts on the right, departments as a list on the left. Statuses and record kinds have words in both languages; an unknown code is shown as it is. The rights notice stays at the bottom of every tab.

No calculation, storage or command changed.

## Files
`apps/desktop-ui/src/{concept_ui,cue_ui,i18n_en,library_ui,production_ui,sections,signal_ui}.rs`, `style.css`, `tests/production_ui.rs`

## Checks
| Check | Result |
|---|---|
| `cargo test --workspace` (without the Tauri crate) | 1352 passed, 0 failed. `menu_css` (2) and `render` (103) passed again after the last style edit |
| clippy `-D warnings`, workspace and wasm/tauri; `cargo fmt --check` | VERIFIED |
| Real window on Linux, 1600 x 1000 and 1200 x 800: create a master file and departments, export a report; add devices, a link and a limit; add, edit, duplicate, archive, export and re-import cable types; patch a fixture, add three cues, GO, move a cue | VERIFIED |
| Changes tab with real notices | Render test only; not seen in the window |
| English texts | Catalog test only; not seen in the window |
| Windows, macOS, sending to real lighting or Flashback | NOT RUN |

## Skills
frontend-design and ui-ux-pro-max, loaded earlier in the thread. The ui-ux-pro-max search database is not installed in the cloud session.

## Next step
Check on the Windows PC with a real client DWG.
