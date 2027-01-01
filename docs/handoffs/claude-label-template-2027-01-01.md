# Handoff: cable label template (slice 5 of cable IDs, routes and exports)

Owner: Claude (cloud session). Date: 2027-01-01.

## Scope
Per-project label template: three lines with `{field}` placeholders (first line bold), migration 53,
default = the old fixed layout (tested byte-identical). New fields `department`, `route_type`.
Unknown `{field}` is refused on save. Commands `ws_label_template`, `ws_set_label_template`.
`export_labels` uses the template. No editor/preview screen yet (navigation thread owns screens).

## Checks
- cargo test: cablepath-export, cablepath-project-store, cablepath-app-core all PASSED (VERIFIED, cloud).
- Tauri build, clippy, Windows run: NOT RUN.

## Remaining
Label editor with preview, SVG export, PNG export (rasterizer crate: licence and offline check first).

## Storage & Cleanup Report
- Disk before: about 2 GB free (98% used) when a link step failed with the disk nearly full.
- Removed: `target/debug/incremental` (2.9 GB) and stale test binaries older than this session's latest build in
  `target/debug/build/cablepath-{app-core,export,project-store}` (about 50 GB; regenerable).
- Disk after: 29 GB free, 59% used, after a full app-core test rebuild. Remaining `target`: rebuilt test binaries.
- Oversized: `target/debug/build/cablepath-app-core` (debug test binaries about 450 MB each) is the big one; flag at 5 GB.
- Skipped: kept dependency caches and all source. Recommended: prune stale test binaries each session.
