# Handoff: racks, IP list and gear list pages

- Owner: Claude
- Date: 2026-12-23
- Follows: `claude-ui-reskin-led-2026-12-23.md`, `racks-ip-pages-2026-12-23.md`
- Status: PARTIALLY VERIFIED (real window on Linux; Windows and macOS NOT RUN)

## Scope
- **Network and Documentation:** the two pages that only listed things to come are gone. Network opens on the IP list, Documentation on Racks and Gear list.
- **Racks:** the rack is drawn front and rear, one block per placement over the units it takes. Drag a block, move it with the up and down arrows, or type its place in the panel. A click on a free unit aims the form at it. Devices that are not placed yet are listed and can be dragged in.
- **IP list:** one table, a new address is typed in the row under it. Rows named by an open finding are marked. Devices without an address have their own fields. A finding is accepted with a reason typed beside it.
- **Gear list:** the chosen case on top, the merged list under it. One form adds a case, a numbered range, a rack or the tiles of an LED wall. Name, type and weight of a case can be edited.
- CSV text boxes became export buttons (`ws_export_list`: racks, ip, gearlist). An empty list is refused and a file is never replaced.
- Ids of racks, networks and bundles are made by the app. The name of a new case is also its id.

## Also fixed
- Choosing another rack or case did not show it until the next save.
- The gear list named cases by id in the list, CSV and PDF; it now uses the name. Bundle lengths read `10 m`, not `10000 mm`.
- A total weight is not shown when no case states one.
- Edits of racks, IP plan and gear list no longer rebuild the whole screen.
- `tests/live_ui.rs` failed on main since the servers panel: an effect needs an executor in tests. `any_spawner` (MIT, already in the tree through leptos) is now a dev-dependency for that; it is not in the app.
- `tests/render.rs` still looked for channel 32 on the Audio page and two texts had no English entry; the test follows the 16 channels per layer now.

## Decisions
- Lists whose rows hold a field are keyed (`<For>`). An unkeyed list reuses its fields: after one address was saved, the next device showed it as its own.
- A refused edit puts the saved value back (`keep_focus::restore`).

## Checks
| Check | Result |
|---|---|
| Tests of desktop-ui, gearlist, export, app-core | VERIFIED, 0 failed after the merge of main (app-core: its gear and documentation tests again after the merge, all 263 before it) |
| Tests of the other crates | NOT RUN: not changed here |
| clippy on the changed crates, fmt | VERIFIED, except two `collapsible_if` in `rigging_ui.rs` that are on main |
| Real window on Linux at 1600 and 1180 px: racks, IP list and gear list filled, refusals, keyboard moves, exports | VERIFIED. Drag and drop was driven with DOM events, not a real mouse |
| Publish into the show file from the new page, a case made from an LED wall | NOT RUN in the window |
| Windows, macOS | NOT RUN |

## Known limits
Bundle lengths are typed in metres; the rest of the app shows feet and inches first.

## Skills
frontend-design and ui-ux-pro-max. The ui-ux-pro-max search database is not installed in the cloud session.

## Next step
Media server colours, then Lighting and Rigging once their work has landed, then a check of the whole app.
