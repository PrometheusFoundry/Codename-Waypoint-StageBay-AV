# Handoff: patch diagram (slice L3)

Owner: Claude (project thread). Date: 2026-12-23. Scope: draw the sub-diagrams that
`crates/library` already derives, on the Gear page. No second device model, no migration.

## Files
- `crates/library/src/layout.rs`: pure layered layout (columns from sources to sinks,
  barycenter ordering, cycle and self-loop safe, curve paths, label anchors). Same input gives
  the same geometry.
- `apps/desktop-ui/src/diagram_ui.rs`: `PatchDiagram`, one tab per non-empty sub-diagram, SVG
  painted with shared CSS variables only. Mounted under the device editor on the Gear page.
- `i18n_en.rs`: two new entries, and five duplicate keys already on main were removed (they
  made `tests/i18n.rs` fail: Objectif…, Modèle…, Ajouter depuis la bibliothèque, Adaptateurs à
  prévoir, Sous-schémas; the escaped-form entries stay).

## Checks
- `cargo test -p cablepath-library`: 12 + 4 passed (2 new layout tests). VERIFIED.
- `cargo test -p cablepath-desktop-ui --test gear_ui --test i18n`: passed (new SSR test for tabs and nodes). VERIFIED.
- `cargo clippy -p cablepath-library -p cablepath-desktop-ui --all-targets -D warnings`: clean. VERIFIED.
- `cargo check -p cablepath-desktop-tauri`: passes (needed apt libwebkit2gtk-4.1-dev, libgtk-3-dev). VERIFIED.
- wasm32 build of desktop-ui, real window, Windows, macOS: NOT RUN (target not installed here).

## Known limits / next
Read-only view: wires are edited in the patch panel. Next: drag-to-reposition saved per
diagram (needs migration: take next free number), SVG/PDF export of each sub-diagram from the
same `Layout`, MASTER canvas, power load percent (A16), port-level labels on links.

## Update 2026-12-23 (later): slices L3 and L4 finished
- PRs 245, 250, 260, 261, 263, 266 merged: tabs, SVG export, gearlist lint fix, drag-to-position
  (optional `Gear::diagram_pos`, no migration), MASTER tab.
- Power load (this PR): `Item::power` (`PowerSpec`: draw_w, capacity_w, source, all optional),
  `crates/library/src/power.rs` (`loads`), "Charge électrique" table under the diagram and three fields on
  the device editor. A downstream device with no draw makes the load unknown, never 0. Pass-through
  sources (capacity, no draw) count 0 unless a draw is typed. Rounded up to a tenth of a percent.
  The estimate notice ("à faire valider par une personne qualifiée") is PROPOSED wording.
- Checks: library power tests (3) and the earlier 15; gear_ui and i18n pass; Tauri crate check passes;
  clippy clean on gear and library. render test `audio_workspace_shows_console_strips_and_says_it_is_offline`
  failed on main before this change (not mine); clippy on desktop-ui fails in rigging_ui.rs (not mine).
  NOT RUN: wasm32 (drag handlers), real window, Windows, macOS.
- Left: Socapex circuits and 120/208 V per output, LED wall power into the same table, power draws in
  library models (need a datasheet source per figure), per-port IP and resolution notes (A11).

## Update 2026-12-25: PDF export of the patch diagrams
- `crates/export/src/diagram_pdf.rs`: vector PDF, one landscape Letter page per diagram (MASTER included),
  scaled down (never up) to fit, boxes as rectangles, links as cubic curves in the diagram colour,
  real text. Caller gives plain geometry; the export crate does not depend on the library crate.
- `Edge::curve()` (library) reads the SVG path back as one cubic; `svg::rgb()` shares the print palette.
- `Workspace::export_patch_diagrams_pdf`, Tauri command `ws_export_patch_diagrams_pdf`, second button
  "Exporter (PDF)" next to the SVG one on the Gear page (callback now takes `true` for PDF).
- Checks: export 15 tests (4 new), library 26 (1 new), app-core gear_doc 4 (PDF assertions), desktop-ui
  gear_ui 9 and i18n 7, clippy `--no-deps` on export and library clean. A page was rendered with
  pdftoppm and looked at (boxes, curve, accented text, header). VERIFIED.
- NOT RUN: Tauri crate check (no gtk/webkit libs in this session), wasm32 build of desktop-ui, a real
  window click on the new button, Windows, macOS. Pre-existing and not mine: clippy errors in
  `crates/ledwall` (sort_by, chunks_exact_mut) on workspace-wide clippy; `cargo fmt --all` rewrites
  about 25 unrelated files on main (format only the files you touch).
- Storage (2026-12-25, cloud, `df`/`du` approximate): disk before 9.1 GB used of 252 GB, after the builds 60 GB used (target 50 GB, over the 10 GB flag). Removed `target/debug/incremental` and test executables over 50 MB; dependency rlibs kept; no `cargo clean`. Built with `CARGO_INCREMENTAL=0 -j2`.
- Still left on the diagram: Socapex circuits and 120/208 V, LED wall power in the load table,
  routes (matrix) drawn in the diagrams, port-level notes on links, locks per area (A2).

## Storage & Cleanup Report
Cloud session, measured with `df` and `du` (this session's disk is a shared allowance, so figures are approximate).
- Disk space before session: first reading late in the session, 27 GB free of 252 GB (61% used); the volume had reached 0 free three times earlier, which caused linker "Bus error" failures until cleaned.
- Disk space after session: 33 GB free (53% used).
- Storage recovered: about 6 GB at the final cleanup (target 33 GB to 27 GB); earlier cleanups freed up to about 38 GB each time.
- Build artifacts removed: test executables over 20 MB under `target/debug/deps` and `target/debug/incremental`. Dependency rlibs kept. One earlier broad glob delete forced a full rebuild.
- Remaining oversized directories: `target` is 27 GB (over the 10 GB flag); `target/debug` holds nearly all of it.
- Cleanup intentionally skipped: no `cargo clean` (not justified, rebuilds take 5 to 10 minutes here); sources, manifests, lockfiles and git state untouched.
- Recommended: run `cargo clean -p` for the large UI test binaries at the start of the next session, build with `CARGO_INCREMENTAL=0 -j2` to avoid disk and memory exhaustion.
