# Handoff: Live Operations phase 3, lower thirds and PNG stills (ADR-0018)

- Owner: Claude (cloud session). Date: 2026-12-27.
- Scope: two new kinds in the one cue list, `lower_third` and `still`, a Details inspector for both, and a Stills section on the Live Operations page. Ideas only from other products; no code copied.

## What it does
- A lower third is a name line and an optional title line on a plate (place, size, colours, plate opacity, fades, output, layer). A still is a PNG laid over the picture (place, size, opacity, fades, output, layer).
- GO sends them to the media player as its own `text` and `image` cues (`crates/showctl/src/graphics.rs`, `player_cue`), so no second renderer exists. Stills ask the player to keep transparency (`alpha: keep`).
- The cue's Duration is how long the graphic stays. 0 keeps it until a Control cue Stop names it by number (control cues now accept `lower_third` and `still` targets).
- Preflight (Live Operations) and the stored-list checks refuse an empty name line, bad colours, a non-PNG still, and a missing PNG file. A PNG without transparency is allowed.
- The Stills section lists every graphic cue with its status and adds a still (path) or a lower third (two lines, 5 s hold).

## Files changed
- `crates/showctl/src/graphics.rs` (new, pure, 6 tests), `cues.rs` (two `CueKind` variants), `lib.rs`.
- `crates/project-store/src/lib.rs`: migration 46 rebuilds `cues` with kinds `lower_third`, `still` and `slide` (reserved for phase 2, so the slides slice needs no cues migration). Tests in `tests/cuelist.rs` (round trip, upgrade from 45).
- `crates/app-dto/src/showcontrol.rs`: payload helpers and engine mapping (1 test).
- `crates/app-core/src/showcontrol.rs`: validation, `still_file_info`; `tests/graphics_cues.rs` (3 tests).
- `crates/liveops/src/lib.rs` plus `tests/graphics.rs` (4 tests).
- `apps/desktop-ui`: `graphics_ui.rs` (fields, Stills panel, 5 tests), add bar and Details tab in `media_server_ui.rs`, `cue_ui.rs` (labels, control targets), `show_run.rs` (`run_graphics`), `liveops_ui.rs` (mounts the panel, one line), `i18n_en.rs`.

## Checks and outcomes
| Check | Result |
|---|---|
| `cargo test -p cablepath-showctl graphics`, `-p cablepath-liveops`, `-p cablepath-app-dto`, `-p cablepath-app-core --test graphics_cues --test control_cues` | VERIFIED, passed |
| `cargo test -p cablepath-project-store --test cuelist` | VERIFIED, 11 passed (incl. upgrade from 45) |
| `cargo check -p cablepath-desktop-ui --tests` (native) and `--target wasm32-unknown-unknown --no-default-features --features tauri` | VERIFIED, compile |
| desktop-ui tests (graphics_ui unit tests, i18n) | see the PR; the box killed one run for memory |
| Real window, Tauri build, Windows run, screenshots of the new panel, a graphic shown on a real output | NOT RUN |
| Workspace clippy, full test suite | NOT RUN |

## Known limits
- The Stills panel does not show the PNG size or whether it has transparency, because reading a file from the page needs a new host command (the phase 1b thread owns host commands). `still_file_info` and `png_info` already do the reading; only the command and a checkerboard preview are missing.
- A lower third is one player text cue: both lines share one font size. A big name over a small title needs two cues or a player change.
- Nothing stops a graphic when its hold ends except the player's own `duration`; the engine ends the cue at the same time. UNVERIFIED in a real player window.
- Position uses the player's text alignment and a 5 % offset for stills; exact safe areas are not modelled.
- Slides (phase 2) reserve the `slide` kind in migration 46 but have no code here.

## Next step
Host command `still_info(path)` plus a checkerboard preview in the Stills panel; run a lower third and a transparent PNG on a real output on Windows; then phase 2 slides can use the reserved kind.

## Storage & Cleanup Report
- Disk space before session: 53 GB free of 252 GB at the first measure (`df`), `target` 7.3 GB after builds.
- Disk space after session: see the PR; no cleanup was needed.
- Storage recovered: none; nothing removed.
- Build artifacts removed: none.
- Remaining oversized directories: `target` is 7.3 GB, over 5 GB; kept to avoid a long rebuild.
- Cleanup actions intentionally skipped: all.
- Recommended maintenance: none.
