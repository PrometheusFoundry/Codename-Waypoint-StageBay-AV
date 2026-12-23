# Right-click menus (inventory and status)

Source: `apps/desktop-ui/src/ctx_menu.rs` (one menu for the whole window).
Rule: no second implementation. An entry presses a control the page already
shows (same command, same disabled state) or puts the cursor in the field where
the new thing is typed. A control the page does not show is absent.

## Levels

1. **Object**: cable (table, track, explorer, plan path), plan point, drawing
   tab, LED wall, console strip, table/list row (`tbody tr`, `li`, `.server`),
   text field.
2. **Panel / page**: empty space shows `page_items` for the active section.
3. **Workspace**: Settings and Command Palette, always at the end.

## Added in this change

- Page menus for every section (table below).
- Every row gets "Copier la ligne" next to its own buttons.
- Row buttons that remove or reset (label or test id) ask once more in the menu
  (`destructive`).
- Takeoff multi-selection: right-clicking an unticked row ticks only it;
  right-clicking a ticked row keeps the selection. With 2+ ticked cables the
  menu is titled "N câbles sélectionnés" and offers the bulk bar (assign type,
  assign department, validate, export CSV/Excel/PDF), copy IDs, deselect.
- Tests: `destructive` rules, and a scan that every test id used by
  `page_items` still exists on a page.

## Page menus (empty space)

| Section | Entries (shown when the page shows the control) |
|---|---|
| Drawings | trace, calibrate, fit, add drawing, replace, undo last cable |
| Takeoff | export, collapse groups, tick all |
| Library | new type, export, show archived, search |
| Equipment / Stock | pick file, accept all, apply, discard (stock: search) |
| Reports | export DXF, labels, pull list CSV, takeoff |
| Cues | new cue, new fixture |
| Lighting | universes, plot, MVR import, take off the plot |
| Live | new cue, rewind |
| System design | new device, link, limit |
| Gear | new item, new module, export, export diagrams |
| Racks | new rack |
| IP list | new network, new entry |
| Gear list | new case, new bundle, export, publish |
| Video & LED | create wall, import, export pixel map, drawings |
| Rigging | new projector, camera, hung group, hoist, load; delete the one shown |
| Audio | mixer / processing view, console link |
| Production | refresh, new show |
| Project | pick/replace drawing, save, close, backups, new department |
| Settings | reset all shortcuts, backups, archive |

## Not covered (missing capability or owned elsewhere)

- Media Server: the player's own window and menus.
- Validation filter (errors only / warnings only) is a select, not a button.
- Spec items without a backend: duplicate project, rename project, delete project,
  copy/paste channel settings, EQ/comp/gate band menus, sends, reverse connection,
  Go to cue from a row, DMX conflict inspector, submenus.
- Rows give only the buttons that exist on them; per-object extras (Duplicate,
  Rename) appear only where the page has that button.

## Checks

- Unit tests and i18n scan: run (see handoff). Clippy wasm: see handoff.
- Real window / browser right-click run, keyboard and FR/EN visual check, edge
  placement: **NOT RUN** in this session.
