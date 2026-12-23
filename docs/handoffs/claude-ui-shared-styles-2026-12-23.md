# Handoff: shared styles and reskin plan

- Owner: Claude
- Date: 2026-12-23
- Follows: `claude-ui-live-view-2026-12-22.md`
- Status: PARTIALLY VERIFIED (real window on Linux; Windows and macOS NOT RUN)

## Scope
One style for fields, lists, checkboxes, sliders, panel titles and panel widths, and the plan for the reskin: `docs/design/design-system-2026-12-23.md`.

## Also fixed
- Main could not be built at all: `cablepath-showctl` was declared twice in the desktop crate after two merges.
- Seven texts of the equipment page had no English entry, so `i18n.rs` failed on main.
- The audio console link switch looked like plain text. It is a button and says what it does.

## Decision
Faders are a horizontal slider turned by CSS. With `writing-mode`, WebKit draws the fader upright but reads the pointer from left to right, so every click set it to the middle.

## Files
`apps/desktop-ui/style.css`, `apps/desktop-ui/src/{audio_ui,i18n_en}.rs`, `apps/desktop-tauri/src-tauri/Cargo.toml`, the design document

## Checks
| Check | Result |
|---|---|
| `cargo test --workspace`, Tauri crate included | 1592 passed: 1591 in the full run, the i18n test passed after its fix |
| clippy `-D warnings`, fmt | VERIFIED |
| Real window on Linux: all pages at 1600 and 1180 px, a fader follows three clicks, show desk and right-click menus again | VERIFIED |
| Windows, macOS, a real console | NOT RUN |

## Skills
frontend-design and ui-ux-pro-max. The ui-ux-pro-max search database is not installed in the cloud session.

## Next step
The reskin, page by page, in the order of the plan.
