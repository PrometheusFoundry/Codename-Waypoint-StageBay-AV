# Whole drawing in the small preview, 2026-12-26

Owner: GIDEON. Scope: a real large DWG inside Cable Path, end to end from the project intake.

- Checked with one real 84 MB client DWG kept outside git: dropped on a project, applied (about 80 s
  in the cloud container), and the whole drawing shows in Cable Path with colours, text and layers.
- Fixed: the Explorer preview drew the first 1,500 paths over the full extents, so a drawing with far
  strays showed a dot. It now shows the viewer's picture, framed like the main view.
- Fixed: the large drawing warning is translated.
- `webhost` (test harness) answers `ws_plan_view`, so the browser check covers the full drawing.
- Limits: 3D solids and some entities are not drawn (30,436 in that file); reading runs in one step.

Checks (Linux): desktop-ui `render`, `i18n` and `i18n_msg` tests, wasm32 build, clippy on the touched
crates, Chromium run with the real core: VERIFIED. Tauri window and Windows: NOT RUN.
Skills: none invoked for this change. SpannerCG: not available.
Next step: check opening time on the Windows PC.

## Storage & Cleanup Report
Disk available before: 48 GB; after: 47G. Removed: the working copy of the client DWG and
its test project. `target/` is 10G (flag 5 GB). `cargo clean` skipped: not justified.
Recommended: none, the container is temporary.
