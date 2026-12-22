# StageBay right-click menu (2026-12-22)

- **Owner:** Claude, UI rework
- **Scope:** replace the browser's right-click menu everywhere.
- **Status:** VERIFIED on Linux in the real window; Windows and macOS NOT RUN.

## What changed

- `apps/desktop-ui/page-menu.js` stops the browser menu for the whole window and
  gives the StageBay menu the clipboard. `crates/showplayer/host/bridge.js` does
  the same inside Flashback, whose own menus stay.
- `apps/desktop-ui/src/ctx_menu.rs` finds what is under the pointer and builds the
  menu: cable (plan, table, tracks, explorer), plan point, drawing tab, LED wall,
  console strip, table or list row, text field, or the page itself on empty space.
- Cables get their commands from the project handles. Other rows run the buttons
  already on the row, with the same label and disabled state, so a new row button
  shows in the menu without extra code.
- Deleting a cable or a wall asks once more inside the menu.
- Keyboard: menu key or Shift+F10 opens it; arrows, Home, End, Enter, Escape work.
- The old cable row menu in `takeoff.rs` is gone. Its "copy the ID" command could
  not run in the app (the page's security policy refuses built functions); the
  new one works.

## Dependency

`web-sys` is now named in `apps/desktop-ui/Cargo.toml`. It was already in the
tree through Leptos, same version (MIT or Apache-2.0, offline, no new code
shipped beyond a few DOM bindings).

## Checks

- Interface and player suites pass; clippy with warnings denied and fmt clean.
- Real window on Linux: menus opened on every kind of target above; trace from a
  point, add a point, finish, edit a trace, delete a cable, delete a device, move
  a cue, fader to 0 dB, rename, cut and paste were run from the menu.
- NOT RUN: Windows (paste permission included), macOS, Flashback's own menus.

## Next step

The cue and live view.
