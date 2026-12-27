# Keyboard shortcuts

One registry: `apps/desktop-ui/src/keymap.rs` (`Action`, `Chord`, `Keymap`, `dispatch`).
The palette, the Réglages card, the toolbar tooltips and the reference overlay (Shift+?) all read it.
Two window listeners use it and nothing else: the global one in `shell.rs` and the plan one in
`workspace.rs`. Do not add a third; add an `Action` or a palette command instead.

Ctrl is Cmd on a Mac. Keys are saved per computer (Réglages, Raccourcis clavier), with conflict
detection, "Remplacer", per-action reset and reset all. Profile import/export is not built.

## Bound keys (defaults)

| Keys | Action | Scope |
| --- | --- | --- |
| Ctrl+K, Ctrl+P, Ctrl+Shift+F | Command palette (commands, pages, cables) | global |
| Ctrl+S | Save: explains that every change is already saved (opens the palette on it) | global |
| Ctrl+N, Ctrl+O | Projets (create or open live on that page) | global |
| Ctrl+, | Réglages | global |
| Ctrl+F | Search the cable list | global |
| Ctrl+Shift+E | Export (Rapports) | global |
| Ctrl+Shift+I | Import a drawing | global |
| Shift+?, F1 | Shortcut reference | global |
| Alt+1 to Alt+8 | Project, Plans, Takeoff, Equipment, Design (signal flow), Video and LED, Network, Documentation | global |
| Ctrl+Tab, Ctrl+Shift+Tab (also Ctrl+PageDown/PageUp) | Next / previous workspace of the bottom bar | global |
| Ctrl+Alt+PageDown, Ctrl+Alt+PageUp | Next / previous drawing tab (wraps; nothing with one drawing or while a call runs) | global |
| [ | Fold the sidebar | global |
| V, H | Select, Pan | plan |
| L (also R) | New route | plan |
| E | Calibrate | plan |
| F, Ctrl+0 | Fit to drawing | plan |
| + / = , - | Zoom in, out | plan |
| Ctrl+Z | Take back the last traced cable (same as Édition menu) | plan |
| Enter, Backspace, Esc | Finish route, remove last point, cancel / deselect / close | fixed |
| Space | Pan (held) on the plan; GO in Live Mode | fixed |

Plan keys only work on the Plans page. Plain keys never fire while a text field has focus.
Ctrl+A/C/V/X/Z/Y stay with a focused field. Alt+digit uses the physical digit, so it also works
on a Mac (Option+1 types another character) and on a French keyboard.

## Requested but not bound (the feature does not exist)

Save As, Redo, Quick copy/cut/paste/duplicate of objects, Delete selection, Group/Ungroup, Rename (F2),
Edit (Ctrl+E), Join (Ctrl+J), Move/Rotate/Zoom tools (M, R as rotate, Z), 100% zoom (1), Hide routes
(Shift+L), Refresh calculations, Diagnostics, Project logs, Measurement tools (Measure is listed in
the palette as not available), Import (generic) beyond drawings. Each becomes a one-line addition
(a `CommandId` plus `default_chords`) when the feature lands.

## Conflicts resolved

- R was already "new route" (stage 11a). The request gives L to routes and R to rotate, but there is
  no rotate tool, so L was added and R kept.
- Ctrl+Z was reserved for text fields. It now also takes the last trace back, but only outside a field
  and only on the plan (`dispatch` refuses reserved chords while typing).
- Alt+digit on a Mac: Option+digit normally types a character; handled with `KeyboardEvent.code`.
- Live Mode: Space = GO and the Panique button are untouched (no new plain key is global).
