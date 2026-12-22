# Handoff: UI redesign after professional editing suites

- Owner: Claude (project thread, main session). No subagent, NVIDIA model or named specialist took part.
- Model: Mubeen asked for Opus 5.6 for this work. `CLAUDE.md` pins GIDEON to Opus 5.5; that pin is unchanged.
- Date: 2026-12-21 (work finished 2026-12-22 UTC)
- Status: PARTIALLY VERIFIED (Linux window and browser only; Windows and macOS NOT RUN)

## Scope
1. Restyle `apps/desktop-ui` after DaVinci Resolve, Final Cut and Premiere: neutral greys, small dense type, flush panels, no cards or pills, icon tools with tooltips.
2. Add a "Pistes" tab: each cable is a track, each segment a clip, with the reel under it.
3. Fix the Live page: its root class `live` collided with a badge style and shifted the page. It is now `live-mode`. The explorer stays hidden there on purpose.
4. Let the Cable Path viewer open a DWG or DXF from the system file window, with or without a project.

No change to the data model, the store, the engine or any length calculation.

## Files changed
- `apps/desktop-ui`: `style.css` (rewritten), `fonts/`, `index.html`, `src/{tracks_ui,shell,takeoff,app,plan,project_ui,api,workspace,workspace_state,schedule_tabs,sidebar_objects,menu_ui,icons,lib,i18n_en}.rs` and page modules, `tests/{render,tracks_ui,schedule_tabs}.rs`
- `apps/desktop-tauri/src-tauri`: `Cargo.toml`, `src/lib.rs` (`pick_path` command; `open_dxf` runs off the main thread)
- `scripts/e2e/flow.py`: opens the takeoff tab before reading rows
- `docs/third-party/{open-sans,tauri-plugin-dialog}.md`, `docs/design/ui-resolve-*.png`

## Decisions
- Open Sans (OFL) is bundled, so nothing is fetched at run time.
- `tauri-plugin-dialog` is pinned at 2.8.4 and called only from Rust. The web view gets no new permission.
- "In the cable path selection I want to be able to see the dwg inside of it" was read as: the Cable Path viewer shows the DWG.
- Typing a file path is still possible, folded under "Par chemin".

## Checks and outcomes
| Check | Outcome |
| --- | --- |
| `cargo test -p cablepath-desktop-ui` | VERIFIED: 286 passed, 0 failed (after merging main) |
| `cargo test -p cablepath-desktop-tauri` | VERIFIED: 2 passed, 0 failed |
| Clippy on both crates, all targets, `-D warnings`; `cargo fmt --check` | VERIFIED: clean |
| Real app in a Linux window (Xvfb): start, open a DWG through the file window without a project and again inside a project, trace 3 cables, table, LED wall, cues, live, other pages | VERIFIED on a synthetic R2018 DWG; no alert shown |
| Browser demo, FR and EN, 1000 to 1600 px wide | VERIFIED: no page error, no overflow (before the last spacing fix; 1600 px FR repeated after it) |
| Tests of the other crates | NOT RUN (not changed here) |
| `scripts/e2e/flow.py` | NOT RUN after its edit |
| Windows, macOS | NOT RUN |
| A real client DWG in this interface | NOT RUN |

| Trace RACK-01 to SPK-L with real mouse clicks in the browser demo, FR and EN, at 1600, 1366, 1200 and 1000 px | VERIFIED: Finish is visible and clickable, no control overlaps, the destination is recorded |

## Trace fix (from the Windows check of af130b4)
A click 10 px beside a marker, or on its name, used to add a free point: the cable had no destination and a straight-line length (about 53 ft instead of 131 ft in the demo plan). A click within 14 px now picks the equipment, else the nearest vertex, and a name picks its equipment. Further away it is still a free point. Cables already traced that way are not changed.

## Known issues
- A large DWG is slow and heavy: an earlier project run of an 85 MB file took about 30 s and 3.5 GB of memory.
- Panels resize and hide but cannot be dragged to another dock. Hiding the inspector or the tracks is not remembered between sessions.

## Skills used
using-superpowers, brainstorming, frontend-design, verification-before-completion.

## Next step
On the Windows PC, build this branch and open one real DWG from the Cable Path page.
