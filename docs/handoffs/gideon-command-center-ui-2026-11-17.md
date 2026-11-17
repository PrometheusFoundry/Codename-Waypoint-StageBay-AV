# Handoff: Command Center UI (GIDEON, cloud session)

- **Owner:** GIDEON (cloud session)
- **Date:** 2026-11-17
- **Branch:** `feat/command-center-ui`, based on `feat/store-hardening`
- **Scope:** Rework the desktop UI into the "CablePath AV Command Center" layout
  from the "CablePath AV Waypoint Project Dashboard" tab of the update-log
  sheet, using real core data only.

## What changed

- **Domain (`crates/domain`)**: new `summarize(&[CalculationResult]) -> TakeoffSummary`
  (route count, resolved count, unresolved ids, total required of resolved
  routes, stock lines grouped by catalog revision and length, per-route
  margin = stock minus required). Only resolved routes with a selected stock
  count. The total uses `checked_add` and is `None` above 2^53 um (refused,
  never rounded). Tests: `crates/domain/tests/summary.rs` (4).
  Honest note: `summarize` was written before its tests, not red-first.
- **DTO (`crates/app-dto`)**: `ProjectSnapshotDto.summary: TakeoffSummaryDto`
  (required key), plus `StockLineDto` and `RouteMarginDto`.
  `total_required_resolved_um` uses `required_option` (explicit `null`).
- **App core**: `ProjectSource::calculate_all()` (positional, `list_routes`
  order); `snapshot()` computes the summary from the same results it returns.
  New fixture `apps/desktop-ui/fixtures/snapshot.json`, pinned by
  `snapshot_equals_committed_fixture` (`UPDATE_FIXTURES=1` regenerates).
- **UI (`apps/desktop-ui`)**, French, dark theme:
  - Title bar: "Hors-ligne" and "Brouillon · non figé" chips (no frozen
    revision is claimed; revisions arrive with M1.5), engine version.
  - Toolbar: unit control m / µm / m + µm (display only, same integer),
    cable search (Ctrl+K focuses it).
  - Left: cable list with status dots and filter; "Calques CAO (DXF)" and
    "Blocs équipements (INSERT)" as labelled not-built panels.
  - Centre: route strip (widths are `flex-grow` = core µm, set through
    CSSOM so the strict CSP holds; no arithmetic), "Plan CAO 2D" not-built.
  - Right: Inspecteur câble with tabs 1. Formule µm / 2. Physique & AV
    (not built) / 3. Règles & audit; Attribution magasin TKNL with the
    core margin.
  - Bottom: Tiroir takeoff with bordereau, core total, unresolved count
    (excluded from total), stock requis, a per-cable table, and disabled
    exports XLSX / PDF A1 / CSV étiquettes ("Pas encore construit (M5)").
    Escape closes it.
  - `index.html` is `lang="fr"`; `style.css` rewritten.
- Screenshot (synthetic data): `docs/screenshots/command-center-synthetic.png`.

## Checks and outcomes

| Check | Result |
|---|---|
| `cargo test --workspace --exclude cablepath-desktop-tauri` | VERIFIED, all pass |
| `cargo test -p cablepath-desktop-ui --features demo` | VERIFIED, 41 render tests pass (8 new) |
| `cargo clippy` workspace (no tauri) and UI `--features demo`, `-D warnings` | VERIFIED, clean |
| `cargo clippy -p cablepath-desktop-ui --target wasm32-unknown-unknown --features tauri` | VERIFIED, clean |
| Browser demo (wasm-bindgen 0.2.129 + Playwright Chromium) | VERIFIED: renders, no console errors, Ctrl+K focuses search, filter leaves 1 row for "R-003", Escape closes drawer |
| `cargo check -p cablepath-desktop-tauri` | NOT RUN (cloud lacks GTK); needs the PC |
| Tauri window with a saved project | NOT RUN; needs the PC |

## Known issues

- Unresolved segments are drawn at the end of the route strip (the core lists
  them separately from contributions), not at their position in the route.
- "Physique & AV" (cable limits such as HDMI 15 m) is a not-built panel; the
  limits need an approved rule source before they appear.
- Labels from the data (e.g. "Vertical rise") stay in the language they were
  saved in.

## Exact next step

On the PC: fetch `feat/command-center-ui`, `cargo tauri dev`, open a saved
`.cablepath` project and the synthetic demo, and screenshot the window.
