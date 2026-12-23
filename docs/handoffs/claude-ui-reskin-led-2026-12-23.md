# Handoff: Video and LED page

- Owner: Claude
- Date: 2026-12-23
- Follows: `claude-ui-reskin-project-equipment-2026-12-23.md`
- Status: PARTIALLY VERIFIED (real window on Linux; Windows and macOS NOT RUN)

## Scope
- **Start page:** new wall, open a `.ledwall` file, or one of the LED Wall Tool examples with their walls listed.
- **Middle of the page:** Wall, 3D view, Composition, Canvas and Labels are now large views. They were tabs in a 220 px strip, where the 3D view showed nothing. The strip under them holds tables only, and follows the view (Composition opens Slices, Labels opens the label list).
- **Right panel:** problems first, then the wall in three groups (wall, cabling, position). Composition and Labels put their own settings there.
- **Left panel:** walls as rows with their size, one line per processor that opens, import closed by default.
- Totals and "no problem found" are one line under the drawing. Tables name the wall instead of `#1`.

## Also fixed
- Every saved edit rebuilt the whole screen, so the page went back to the first wall and first tab. `app.rs` now rebuilds it only when something other than the LED, gear or cue documents changes. The racks, IP and rigging documents still rebuild it: their pages were not checked for this.
- The field in use kept neither the keyboard nor what was typed after the previous field was saved. `keep_focus.rs` finds it again.
- The first label of a processor canvas was cut at the top.

## Files
`apps/desktop-ui/style.css`, `apps/desktop-ui/src/{ledwall_ui,ledwall_label_editor,app,keep_focus,lib,i18n_en}.rs`, `crates/ledwall/src/pixel_map.rs`, `apps/desktop-ui/tests/ledwall_ui.rs`

## Checks
| Check | Result |
|---|---|
| `cargo test --workspace` | 1635 passed, 1 failed: an inline style in `diagram_ui.rs` that is also on main and is fixed by PR 250 |
| clippy `-D warnings`, fmt | VERIFIED, except one `collapsible_if` in the gear list crate that is also on main |
| Real window on Linux at 1600 and 1180 px: example opened, all views and tables, composition edit, processor edit, label template copied, wall made too large | VERIFIED |
| A user's own `.ledwall` file through the file window, Windows, macOS | NOT RUN |

## Skills
frontend-design and ui-ux-pro-max. The ui-ux-pro-max search database is not installed in the cloud session.

## Next step
Audio, then Network and Documentation, the media server colours, Lighting, and a check of the whole app.
