# LED wall final pass over every tab (2026-12-26)

Owner: LED wall rebuild thread. Scope: compare every tab of the Video & LED page
with the upstream ledwalltool v1.3.1 screenshots (`docs/images/app-*.png`,
`v13-*.png`) and fix the clear gaps. Template as PNG and "Inside One Canvas"
stay skipped by decision.

## Files changed
- `apps/desktop-ui/src/ledwall_ui.rs`: Start corner select and Max per run input
  for automatic wiring (Data and Power layers); Slices table shows Processor and
  "Server · output" columns; 3D tab buttons Front, Rear, Top, Side, Fit.
- `apps/desktop-ui/src/i18n_en.rs`: entries appended only (no reformat).
- `docs/design/ledwalltool-parity-matrix-2026-12-20.md`: row 26 updated.

## Checks (Linux, cloud)
- `cargo test -p cablepath-desktop-ui --test i18n --test ledwall_ui`: 7 + 7 passed. VERIFIED.
- wasm release build and Chromium run against the real core: Start = Top left and
  Max per run = 10 re-wire the Center wall (runs start at the top, 10 panels per
  run, ports renumbered); slices table columns; 3D buttons render. VERIFIED.
- Screenshots of every tab: `/mnt/project-files/ledwall-rebuild/slice4l`.
- NOT RUN: Tauri window, Windows, macOS, comparison with the running Swift app,
  touch input, workspace clippy, full desktop-ui suite, export buttons in the
  browser harness, 3D buttons' camera result in a screenshot after clicking.

## What still differs from upstream
- Comp template as PNG: skipped by decision (SVG only).
- "Inside One Canvas" split pieces: skipped by decision.
- Processor Map "Export PNG..." button is not built (SVG export exists).
- Add input / Add panel pickers are not built; walls and processors use the
  existing sidebar forms.
- Distro strip (PR 335): chips can overlap on split walls; fiber and backfeed
  are not in the strip.
- Camera Front/Rear/Top/Side presets use our own angles (0/180/90 degrees and
  89 degrees elevation); upstream's exact presets are not public. UNVERIFIED.
- Toolbar of the Data layer wraps to a second row on narrow windows; the 3D
  controls row also wraps (Fit on its own line at 1600 px).
- Project Settings is a page tab in StageBay, not an inspector panel.
- Harness note: `webhost` does not implement the new startup commands
  (`ws_open_scratch`, `project_snapshot`, ...); the screenshots used a page-only
  shim, no repository change.

## Storage & Cleanup Report
- Disk space before session: 19 GB used of 252 GB (50 GB free reported by df).
- Disk space after session: 19 GB used (28 percent).
- Storage recovered: none; no cleanup performed.
- Build artifacts removed: none.
- Remaining oversized directories: `target/debug` about 8.3 GB (over the 5 GB flag; `cargo clean` not justified).
- Cleanup actions intentionally skipped: `target/debug` kept to preserve compile time.
- Recommended maintenance: delete `target/debug/incremental` if disk gets tight.
