# Handoff: Live view, Cues page and the show runner

- Owner: Claude
- Date: 2026-12-22 (joined with main and checked 2026-12-23)
- Follows: `claude-ui-context-menu-2026-12-22.md`
- Status: PARTIALLY VERIFIED (real window on Linux; Windows, macOS and real equipment NOT RUN)

## Scope
One desk for running a show, used by both Cues and Live: the current segment with its countdown, the next cue, the planned and real times, and how late or early the show is. A reference screenshot from the user set the direction; no name, logo or text of that product is used.

## Decisions
- `ShowRunner` (`show_run.rs`) belongs to the window, not to a page. The show keeps running while another page is open. Cues edits the list and Live operates it, on the same engine. Light and OSC outputs are off at every start and for every new project.
- Times come from the computer's clock. A cue without a length shows no length and no end; nothing is guessed.
- The planned start is stored in `show_plan` (migration **35**). It is held from the first GO, so midnight does not move it.
- A section title is a disarmed memo of zero length, so the cue format does not change.
- An edit while the show runs keeps what was played. Panic asks nothing; Stop asks once.
- The old `show_ui.rs` card is gone. A cue list saved again clears the old run of show, so deleted cues do not come back.
- The right-click menu on the audio console strips works again (`.mx-strip`).
- Main's desktop app no longer compiled: `server_run` uses `cablepath_showctl` types and the crate was not a dependency. It is now declared.

## Files
- `apps/desktop-tauri/src-tauri/Cargo.toml`, `Cargo.lock`
- `crates/showctl/src/{cues,live,lib}.rs`
- `crates/project-store/src/{lib,cuelist}.rs` and four upgrade tests
- `crates/app-dto/src/lib.rs`, `crates/app-core/src/{showcontrol,workspace}.rs`, `crates/app-core/tests/show_control.rs`
- `apps/desktop-ui/src/{show_run,live_ui,cue_ui,shell,app,ctx_menu,project_ui,sections,i18n_en,lib,api}.rs`, `style.css`, `tests/live_ui.rs`; `show_ui.rs` removed

## Checks
| Check | Result |
|---|---|
| `cargo test --workspace` (without the Tauri crate), joined with main at `17ad88a` | 1579 passed, 0 failed |
| `cargo test -p cablepath-desktop-tauri` | 2 passed |
| `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` | VERIFIED |
| Real window on Linux: timed start, overtime, Space for GO, automatic next, pause, one minute more or less, typing does not fire GO, stand-by, Stop, edit while running, page change, Panic, back to the start, 1180 px wide | VERIFIED |
| Real window on Linux: right-click menus, console strips included | VERIFIED |
| Windows, macOS, real lights, Resolume, Smode or OSC devices | NOT RUN |

## Known limits
- Server cues show in the list and are timed, but the desk does not send them yet: the server panel is the next show control step.
- The media server page keeps its own cue list.

## Skills
frontend-design and ui-ux-pro-max. The ui-ux-pro-max search database is not installed in the cloud session.

## Next step
Build and check on the Windows PC, then the shared design pass over every page.
