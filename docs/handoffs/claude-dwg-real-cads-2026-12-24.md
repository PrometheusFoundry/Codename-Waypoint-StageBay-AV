# Handoff: real DWG files in the Cable Path plan (2026-12-24)

Owner: Claude (thread "Make Cable Path open real DWG drawings"). Branch `claude/project-thread-ksptg7`.
Client data rule: the nine drawings and one DXF are client files read on the owner's PC folder; they are NOT in git.
Only aggregate counts are recorded below, under neutral labels (A to I).

## Question
"Looks okay but I told you to be able to read dwgs" / "there is no detail, I want the entire CAD visible in the Cable Path section".

## Finding (VERIFIED, cloud Linux release build, real Tauri window driven with WebDriver)
DWG reading already worked; two display bugs made the plan look empty or sparse.
1. **Zoom bug.** `workspace.rs` zoom (buttons, shortcuts) used the line extents as the "fit" frame, while `plan.rs` draws the viewer's core frame. With a loaded DWG the first zoom click jumped to a different frame (34 % or 67 % of "fit") and the canvas looked blank.
2. **Skipped entities.** `cablepath-view` skipped Hatch, Leader, MultiLeader, PolyfaceMesh and Mesh, so plans looked thin.
3. **Fit framing.** The percentile-based core box was thrown off by far-away LED-wall/room content once hatches were drawn.
The synthetic-venue screenshot the owner commented on shows a synthetic file by design.

## Changes
- `apps/desktop-ui/src/workspace.rs`: zoom uses the same fit frame as the plan; new `LayerTools` (filter box, Show all / Hide all for the matching layers) in the toolbar popover and the inspector layer list. `workspace_state.rs`: `layer_filter` signal. `i18n_en.rs`: two strings.
- `crates/view/src/build.rs`: Hatch boundaries drawn as outlines (lines, arcs, elliptic arcs, splines, polylines); Leader and MultiLeader lines; PolyfaceMesh and Mesh edges (each edge once) on an extra layer `3D · mailles`, off by default, capped at 1,000,000 points per drawing (the rest counted in `skipped`); block nesting depth 8 to 12 (stair blocks); "fit" frame = biggest island of occupied grid cells plus islands of at least 5 % of its strokes, ignoring layers that open hidden.
- `crates/view/tests/view.rs`: new test (hatch outline, polyface edges on the mesh layer).
- `crates/view/examples/probe_view.rs` (new, reads only) and `crates/cad/examples/probe.rs` (now also reads a DXF): per-file probes.

## Per-file results (cloud reader, VERIFIED; times on a 4-core cloud container)
All are AC1032 (AutoCAD 2018). "view" = `cablepath-view` display list, after the changes.

| File | Size | Opens | DWG to DXF + parse | Layers | Paths / equipment (cable reader) | View strokes | View note |
|---|---|---|---|---|---|---|---|
| A | 11.4 MB | yes | 2.2 s + 1.1 s | 320 | 55,498 / 11,216 | 200,422 | Points 513 not drawn |
| B | 11.2 MB | yes | 2.3 s + 1.1 s | 315 | 51,279 / 11,018 | 201,190 | Points 408 |
| C | 88.7 MB | yes | 14.8 s + 10.9 s | 372 | 40,856 / 6,637 | 1,364,655 (incl. mesh layer) | ACIS Surface 20,508, Solid3D 287, Region 56, Point 906; mesh limit reached |
| D | 11.4 MB | yes | 2.8 s + 1.2 s | 315 | 2,666 / 4,046 | 447,409 | Region 496, Solid3D 427, Point 609 |
| D (DXF, R2013, saved by AutoCAD) | 73 MB | yes | n/a + 1.1 s | 315 | 2,666 / 4,046 | 447,409 | identical counts to its DWG |
| E | 8.3 MB | yes | 1.8 s + 0.7 s | 281 | 9,065 / 4,596 | 215,743 | Point 261 |
| F | 8.9 MB | yes | 1.8 s + 0.8 s | 277 | 7,243 / 4,593 | 210,150 | Point 264 |
| G, H, I | 4.5 MB each | yes | 1.2 s + 0.5 s | 256 | about 48,650 / about 8,100 | about 126,000 | Point about 400, Solid3D 54 to 90 |

No file failed to open. D's low path count is real: most of its lines sit in blocks (equipment), not model-space paths; the viewer expands blocks. Drawing D's far-away content (LED walls, room frames) is outside the fit frame but reachable.
The DWG and the AutoCAD-saved DXF of D give the same layer, path, equipment and unsupported counts. Lengths were NOT compared (no calibrated drawing and no traced cable in this run).

## Real window (VERIFIED, Xvfb + tauri-driver, release build, scratch profile)
Import by path then Cable Path: A 11 s import, view 2 to 3 s; C 65 to 73 s import, view 7 to 18 s; D 9 to 12 s, view 1 s. Before and after screenshots (fit and three zooms for A, C, D) are in the project files folder `cablepath/dwg-real-2026-12-24/`. After the fix, C at 745 % shows text, room outlines, hatch outlines and the equipment layout. Layer filter checked on A (filter, Hide all matches).

## Checks
- `cargo test -p cablepath-view --features build`: 7 passed. `cargo test -p cablepath-desktop-ui --test render --test canvas --test workspace_ui --test i18n`: 9+7+105+28 passed.
- `cargo clippy` wasm32 (`--features tauri`) on desktop-ui: clean. `cargo fmt --all`: applied.
- NOT RUN: full `cargo test --workspace`; clippy with `-D warnings` on desktop-ui native (fails on existing dead code `remember` in `media_server_ui.rs`, not touched); `cargo test -p cablepath-desktop-ui --release` for the whole crate (the `audio_ui` test hits "queries overflow the depth limit", existing).
- NOT RUN: Windows or macOS, the owner's PC, tracing a cable on a real DWG, length comparison between DWG and DXF.

## Known limits
- Not drawn: hatch fills and patterns (outlines only), ACIS solids/surfaces/regions, Point markers, paper space. Mesh edges only up to the 1M point cap (the layer is off by default).
- Explorer thumbnail stays black for big real drawings (built from traceable paths).
- Opening C reads the file twice (cable reader + viewer) and needs several GB; the startup restore of a scratch project holding it is slow (about a minute of "Chargement des cables").
- The 3 bigger payloads: C's display list is about 72 MB over IPC.

## Storage & Cleanup Report
- Disk before session: 8.9 GB used of 252 GB (60 GB available). After: 26G used, 44G available.
- Build artifacts: `/home/user/target-app` (cloud, outside the repo) 9.6 GB, repo `target/` 1.0 GB. Below the 5 GB/10 GB flags per directory only for the repo target; `target-app` is 9.6 GB (near but under 10 GB). Not removed (rebuild cost; session ends with the container).
- Removed: the client file copies in `/tmp/dwg` and the test scratch profile. Screenshots stay only in the project files folder.
- Skipped on purpose: no `cargo clean`.
- Recommended: keep client DWGs out of the cloud after the run; delete `target-app` when the thread closes.

## Next step
Install the PR build on the PC, open one real DWG, toggle layers, check zoom and fit; then decide on hatch fills and a lighter payload for big files.
