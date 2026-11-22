# FORGE handoff: Waypoint mock-up target layout (2026-11-18)

Owner: FORGE (Sonnet). Branch: feat/waypoint-workspace. Spec:
`docs/design/waypoint-mockup-target-2026-11-18.md`, plus GIDEON's imperial-default
addendum (same task). Local commit only; GIDEON pushes.

## Scope
Mock-up layout: 232 px sidebar (folds to the 52 px rail), 56 px top bar with project
selector and section tabs, 64 px icon-over-label ribbon with DXF|PDF and a Vue menu,
canvas overlays (zoom stack, scale bar, route badge, source/destination callouts),
"Details du parcours" panel, always-visible "Takeoff cables" panel with De/A columns,
filter, search and footer total, "Options d'export" card. Imperial (ft-in) is now the
default display unit.

## Files changed
- crates: cad (`TracedRoute.from_tag/to_tag`, `PlanDto.um_per_unit`), app-dto
  (`RouteSummary.from/to`, `PlanDto.um_per_unit`, both `#[serde(default)]`), app-core
  (`PlanSession::list_routes` fills from/to; the other sources give None). Engine,
  domain, migrations and fixtures JSON untouched.
- apps/desktop-ui/src: shell.rs (rewritten layout), details.rs (new `RouteDetails`),
  takeoff.rs (`TakeoffPanel`, `TakeoffTable`, `ExportOptions`, `row_visible`), plan.rs
  (overlays, `PlanThumb`, ResizeObserver), workspace.rs (ribbon), workspace_state.rs,
  components.rs (`RouteEntry.from/to`, `RouteBadge`, `badges_from`), canvas.rs,
  format.rs, sections.rs, icons.rs, app.rs, plan_demo.rs, lib.rs; style.css.
- Tests: tests/render.rs (12 new, several adapted), tests/canvas.rs (3 new),
  tests/units.rs, crates/cad/tests/venue.rs, crates/app-core/tests/plan_session.rs,
  a serde test in app-dto.

## Imperial default (GIDEON addendum)
- `UnitMode::FeetInches` is `#[default]`; `Workspace::new` uses it. The menu order is
  ft-in, ft-in + m, m, um, m + um (`UnitMode::ALL`). `MetresAndFeet` was renamed
  `FeetInchesAndMetres`, label "ft-in + m", output `131' 2 13/16"^ (40.000 m)`. The
  rounding marker is kept. Stored values and the engine stay integer um.
- Status bar, details panel, takeoff columns, footer total and badge follow the unit;
  stock, margin, rules and badge use `compact()` (one system). The scale bar uses
  1/2/3/6 in then 1/2/5 x 10^k ft in the imperial modes, 1/2/5 x 10^k um otherwise.
- Tests of metric figures now pass `units` explicitly (Breakdown tests, `section_html`
  sets `UnitMode::Both`). New: `default_screen_shows_ft_in`.
- Not done (per instruction): imperial stock catalogs and ft-in input (engine PR).

## Decisions and deviations from the spec
- Callouts: both cyan; the ring/filled marker pair tells source from destination
  (green would read as "verified"; green already means "equipment" on the plan).
- Trace de calcul: "Regles appliquees (N)" shows a neutral dash when N = 0 (a cross
  would read as a failure); other lines are check/cross from core flags.
- Filter is a three-button group (Tous / Resolus / Non resolus), not a dropdown.
- Escape no longer closes the takeoff panel (it is always visible; collapse has a
  button). Escape still closes the layers popover and the Vue menu.
- Panel table default height 180 px, minimum 160 (was 120), max 60 vh. The takeoff
  panel is open by default (`Workspace.drawer` default true).
- `RouteStrip` moved inside the collapsed "Formule detaillee" block (the canvas no
  longer loses 30 px to it). The old inspector tabs live in the same block.
- The "Vue" menu and DXF|PDF group live in `AppView`, so they exist without a drawing.
- The sidebar thumbnail draws at most the first 1 500 paths (display only).
- Badge sits on the middle segment of the polyline (no length summed for placement).
- ResizeObserver (own 4-method extern in `plan::dom`, no new dependency) keeps the
  canvas size right when the sidebar or panel changes; this also covers CRITIC F9.
- `StoredValue::new_local` holds the observer; no Cargo.toml change.
- Recursion limit raised to 512 in `lib.rs` (the larger `AppView` type overflowed
  rustc's 256 query depth under `cargo test --workspace`).
- View prefs added to `Workspace`: `sidebar_collapsed`, `filter`, `show_tags`.

## Checks (all run by me)
- `cargo test -p cablepath-desktop-ui`: 74 render, 7 canvas, 6 units pass. VERIFIED
- `cargo test -p cablepath-cad -p cablepath-app-core -p cablepath-app-dto`: pass. VERIFIED
- `cargo test --workspace`: pass, but `cablepath-desktop-tauri` only builds when
  `apps/desktop-ui/dist` exists (tauri `frontendDist`; pre-existing, not tracked). I
  created and removed an empty dir for the run. PARTIALLY VERIFIED
- clippy wasm demo, wasm tauri, `--workspace --all-targets` (`-D warnings`, with the
  empty dist dir): clean. `cargo fmt --all --check`: clean. VERIFIED
- `grep 'style="' apps/desktop-ui/src/*.rs`: empty (also pinned by a test). VERIFIED
- Browser (Playwright, scratchpad `forgec.js`, `forgec2.js`), 1536x1024 and 1600x960:
  3 routes via the quick action and the ribbon; footer total 87.000 m in metres
  (285' 5 1/4"^ in ft-in); dashboard KPI 87.000 m; badge text equals the details
  panel measured value; callouts RACK-01 / SPK-R; scale bar `10' 0"`; filter
  "Non resolus" gives 0 cables (all resolved); no console errors. VERIFIED (browser)
- Canvas share: 1600x960 default 1080x555 = 39.0 %, collapsed (sidebar and takeoff)
  1260x771 = 63.2 %. 1536x1024 default 1016x619 = 40.0 %, collapsed 1196x835 = 63.5 %.
  1280x720 collapsed 940x315 = 32.1 % (sidebar collapsed, panel open).

## Known issues / NOT RUN
- Tauri window: NOT RUN. The tauri flavour only compiles (clippy). The "Importer un
  DXF" focus of the path field, `PlanThumb` and badges from `RouteSummary.from/to` are
  untested there.
- Scale bar, badge position, callout position and the ResizeObserver run only in the
  browser (SSR has no layout); only pure geometry and the badge text are unit-tested.
- Space/middle-drag after the rework, the Pan button position and `[` while a
  popover is open were not re-run in the browser beyond the traces above.
- At 1280x720 the canvas is 315 px high with the panel open. Raise the minimum
  if that is too small.
- `cargo test --workspace` needs the empty `apps/desktop-ui/dist` (see above).
- Notes, cable type, connector and routing are disabled concepts with "a venir" chips.
- Skills: none invoked (no verify skill run; the browser run is the evidence).

## Screenshots (scratchpad, not in git)
`/tmp/claude-0/-home-user/b116fa92-02cf-5fdf-b97a-0c183cb0c7e6/scratchpad/forgec/`:
`{1536x1024,1600x960}-1-route-selected.png`, `-2-object-selected.png`,
`-3-vue-menu-metres.png`, `-4-collapsed.png`, plus `1280x720-collapsed-route.png`.

## Next step
GIDEON: review, push, then a Tauri window check on the PC.
