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
