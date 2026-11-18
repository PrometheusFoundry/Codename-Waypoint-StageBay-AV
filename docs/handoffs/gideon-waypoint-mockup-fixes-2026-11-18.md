# GIDEON handoff: mock-up layout, CRITIC fixes (2026-11-18)

**Owner:** GIDEON. FORGE built cf2095c (`forge-waypoint-mockup-2026-11-18.md`). CRITIC reviewed it read-only and returned 12 findings.

## Fixed
1. **Top bar.**
   - The SYNTHETIC chip keeps its full bilingual text in `title` and `aria-label`, and shows "SYNTHETIC · EXEMPLE" below 1600 px.
   - The top tabs hide below 1400 px; the sidebar has the same sections.
   - The drawing name has a `title`.
   - The tabs are a `<nav>` with `aria-current`, not a fake tablist.
2. **Callouts.** While a route is selected, its end-equipment plan tags are hidden. The callout carries the tag, so they no longer overlap.
3. **Overlays.**
   - The scale bar and legend sit in one bottom-left column, each on a panel.
   - The concept chip moved into the legend's title.
   - Badges and callouts are clamped inside the canvas.
   - The scale bar hides when no step fits under half the canvas width.
4. **Takeoff table.** `max-height`, not a fixed height, so a short list leaves no blank band.
5. **Footer.** "total projet … (résolus)", with a tooltip saying it does not follow the filter. "1 câble" is now singular.
6. **Escape.** Escape closes the "Vue" menu only. `view_open` lives in `Workspace`, and the consumed event is `prevent_default`ed.
7. **Trace de calcul.** "Parcours calculé" and "Longueur standard vérifiée" can no longer show green under an inconsistent `resolved` flag. A new test covers it.
8. **Tests and CSS.**
   - The no-inline-style test now reads every `src/*.rs` and documents the CSR/CSP assumption.
   - Dead `.sb-gap` CSS is removed.

## Not fixed
- Recursion limit 512: split `AppView` into components later.
- Icon dead-code audit.
- The dock separator's `aria-valuenow`.
- The canvas share at 1280x720 is 31 % by default and 54 % with the sidebar and table collapsed. At 1536x1024 and 1600x960 it is 44 % and 43 % by default, and 63 % collapsed.

## Checks
- `cargo test -p cablepath-desktop-ui`: 75 render, 7 canvas and 6 units tests pass.
- Clippy wasm demo, clippy wasm tauri and clippy native all-targets: clean.
- `fmt`: clean.

**Browser (VERIFIED):** 1536x1024, 1600x960 and 1280x720, three routes:
- footer total 87.000 m, or 285' 5 1/4"↑ in ft-in
- callouts RACK-01 / SPK-R, with the tags not overlapping
- no console errors

**Tauri window on the PC:** NOT RUN.
