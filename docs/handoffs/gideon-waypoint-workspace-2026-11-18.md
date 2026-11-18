# GIDEON handoff: Waypoint drawing workspace, CRITIC fixes (2026-11-18)

- **Owner:** GIDEON (main session). Workers: FORGE A (drawing workspace, 778526d),
  FORGE B (shell, 694ac3b), CRITIC (read-only review). Child handoffs read:
  `forge-waypoint-shell-2026-11-18.md`, `forge-waypoint-workspace-2026-11-18.md`.
- **Branch:** `feat/waypoint-workspace` (draft PR #18, base `feat/ui-revamp`).

## Scope
Integrate FORGE A, bring the canvas to the brief's 65 % minimum, and fix the
CRITIC findings that affect behaviour.

## Changes
- **Canvas share.** The context panel is 320 px (was 340) and the dock bar is 30 px
  (was 34). The canvas is 1228x819 at 1600x960, which is 65.5 % (it was 64.3 %).
- **F1, Space key.** Space pans only when the pointer is over the canvas or
  focus is on the page or drawing. On a focused button or checkbox, Space
  activates the control again. The grab state clears on window blur.
- **F2, preferences reset.** Units, inspector tab, dock open/height and search
  now live in the shared `Workspace`, so they survive the rebuild after each
  trace or undo.
- **F3, stale selection.** `AppView` clears a `Route` selection that is not in
  its entries, for example after an undo.
- **F4, slow drag.** `moved` uses the total displacement from pointerdown, so a
  slow pan no longer reads as a click.
- **F5, contrast.**
  - New token `--accent-fill` #0070a8 (4.9:1 with `--text`) for the primary button,
    the pressed tool, the pressed unit button and the logo. Hover uses #00639a.
  - New token `--err-text` #f28b8b for error text (at least 5:1).
  - `--accent` and `--err` stay for strokes.
- **F7, imperial labelling.**
  - A rounded feet-inches value carries the marker "↑". An exact value (a
    multiple of 1/16 in) has no marker.
  - The stock and margin columns, the inspector margin and the KPI stock follow
    the selected unit system through `UnitMode::compact()`, so a row never mixes
    metric and imperial.
- **F8, selection on unresolved routes.** A selected unresolved route stays red
  and dashed and gains a cyan halo.
- **F10 and F12 (partial).** The duplicate "Hors-ligne" chip and the unused
  `.rail-gap` CSS are removed. Esc no longer closes the dock while typing.

## Checks and outcomes
- `cargo test -p cablepath-desktop-ui`: 62 render, 4 canvas and 6 units tests
  pass. New tests: stale selection, preferences surviving a rebuild, exact vs
  rounded imperial values, `compact`. **VERIFIED**
- wasm clippy (demo), wasm clippy (tauri), `--workspace --all-targets` clippy
  (`-D warnings`) and `cargo fmt --check` are clean. No `style="` attributes.
  **VERIFIED**
- Browser demo at 1600x960 (`trace4.js`, `critfix.js`):
  - 3 routes give 87.000 m.
  - Canvas share is 0.655.
  - ft-in and the open dock survive a trace.
  - Space on the zoom-in button zooms. Space on the dock toggle toggles it.
  - A slow middle-drag and a slow Space-drag keep the selection.
  - No console errors.
  **VERIFIED** (browser build only)
- Tauri window on the PC: **NOT RUN** yet. It is the next step.

## Known issues (deferred, from CRITIC)
- F6: the canvas is mouse-only for picking. Selection works through the
  lists. Arrow-key pan and "Choisir comme point" are not built.
- F9: canvas size is measured on pointer, wheel and resize events, not
  through a ResizeObserver.
- F11: the ARIA on the layers toggle and dock separator needs tidying, and
  the popover click-away misses canvas clicks.
- F12: `.plan` has no min-height at 1280x720 with a tall dock.
- The `ObjectPanel` vertex branch is unreachable.
- The toolbar is crowded at 1208 px while routing (from FORGE A).

## Next step
Run the PC demo of this branch in the `C:\Users\m.ahmed\CablePath-AV-pr4`
worktree, then address F6 and F9.
