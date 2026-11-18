# Waypoint: mock-up target layout (GIDEON spec, 2026-11-18)

Mubeen sent a target mock-up on 2026-11-18 ("I want something like this"). The
image is kept outside git, in the project files at
`cablepath/mockups/waypoint-target-2026-11-18.png`. This spec maps that
mock-up onto the current workspace (PR #18). It supersedes the earlier
**layout** (52 px icon rail, collapsed dock). It does not supersede the tokens
or the hard rules in `waypoint-workspace-spec-2026-11-18.md`, which still
apply.

## Hard rules (unchanged)
- The UI does no arithmetic on lengths. Every length shown is a core value
  (µm) formatted by `format_length`.
- The mock-up's numbers are illustration only. Nothing from it is copied:
  10 % slack, quantities, progress 78 %, "Project Saved", cable types,
  connectors and notes.
- A field the core does not provide yet is shown as a disabled control with a
  "à venir" chip that names the milestone. It never shows a sample value.
- No inline `style=""` (CSP). Use CSSOM `style:prop` or SVG attributes.
- The UI is in French. Use the dark tokens. Keep every existing testid, or
  update its test without weakening it.

## Layout (window 1536x1024 reference; also 1600x960 and 1280x720)
```
┌ sidebar 232 ┬ top bar 56: Projet [selector] · tabs Projet/Plans/Takeoff câbles/Rapports/Réglages · save state ┐
│ logo        ├ tool ribbon 64: icon-over-label tools │ DXF|PDF seg │ Vue ▾                    ┬ details 288 ┤
│ nav list    │ canvas (overlays: zoom stack right, scale bar bottom-left, route badge,        │ Détails du  │
│ Aperçu      │ source/destination callouts)                                                   │ parcours    │
│ projet card │                                                                                 │             │
│ Actions     ├ Takeoff câbles panel (always visible, resizable 160..60vh, collapsible) ───────┼ Options     │
│ rapides     │ header: title · search · Filtre · Exporter ▾ ; table ; footer count · total    │ d'export    │
└─────────────┴─────────────────────────────────────────────────────────────────────────────────┴─────────────┘
status bar 24 (cursor, units, zoom, counts, Hors-ligne) stays at the very bottom.
```
- **Sidebar.** It collapses to the existing 52 px icon rail with `[` or with a
  chevron button. The state lives in `Workspace` and survives rebuilds.
- **Canvas share.** The mock-up gives the canvas about 35 % of the window.
  That is accepted as the default. Collapsing the sidebar and the takeoff panel
  must bring the canvas back to at least 60 %. Report both numbers at
  1600x960.

## Regions

### Top bar
- **Project selector.** A button styled as a select. It shows the project name,
  or the open drawing file, and opens the Projets section. It shows no fake
  list.
- **Tabs.** Projet → Projects, Plans → Drawings, Takeoff câbles → Takeoff,
  Rapports → Reports, Réglages → Settings. Each tab sets `section`. The active
  tab has an `--accent-2` underline.
- **Save state.** It shows the truth: "Non enregistré · en mémoire" in warn
  colour. The synthetic chip and the engine version stay, compact.

### Sidebar
- **Navigation.** Tableau de bord, Projets, Plans, Takeoff câbles, Rapports,
  Réglages, plus Aide as a disabled concept. Each item has an icon and a label,
  and the active item has an accent fill.
- **"Aperçu du projet" card.**
  - The project name, and the drawing name when a drawing is open.
  - Status chip from the core counts: "N/N résolus" (ok), or "N non résolu(s)"
    (warn).
  - Progress bar of resolved over total cables. This is a count ratio, as the
    donut is, and its label says "câbles résolus".
  - "Dernière sauvegarde : aucune".
  - In place of the photo: a mini SVG thumbnail of the open plan (paths
    only), or the empty-plan icon.
- **"Actions rapides".**
  - "Importer un DXF" (live): goes to Plans and focuses the DXF path field in
    Tauri, or opens the demo plan in the browser build.
  - "Nouveau projet" and "Exporter le rapport": disabled concepts with a
    tooltip naming the milestone.

### Tool ribbon
- Icon-over-label buttons (40x52): Sélection (V), Mesure (concept), Parcours
  (R), Câble (concept: assigning a cable type comes with the M2 attributes),
  Annoter (concept), Zoom +, Zoom −, Ajuster (F), Calques. Use separators
  between the groups, as in the mock-up.
- Keep the existing testids: `tool-select`, `tool-pan` (Pan stays reachable
  through H and middle-drag; a small Pan button is fine), `start-trace`,
  `finish-trace`, `zoom-in`, `zoom-out`, `zoom-fit`, `layers-toggle`.
- While routing, the ribbon shows the existing Retirer / Annuler / Terminer
  group.
- On the right:
  - A "DXF | PDF" segmented control. DXF is active. PDF is a disabled concept
    ("fond PDF : à venir").
  - A "Vue ▾" menu holding the unit modes (the existing `UnitControl` options)
    and "Étiquettes des équipements" (show/hide tags, display only).

### Canvas overlays
- **Zoom stack.** A vertical +, −, fit stack at the top right (same handlers as
  the ribbon).
- **Scale bar.** Bottom left. Only when units are known. It uses the current
  view scale and the core's `um_per_unit`, rounded to a 1/2/5 step. It is
  display geometry, not a cable length. If `PlanDto` does not expose the units
  factor, add `um_per_unit: Option<i64>` from the cad crate (it is already
  computed there).
- **Selected-route badge.** A pill at the midpoint of the polyline, in screen
  space, showing the core `measured_path_um`. When `required_length_um`
  differs, the second line reads "requis {value}". When the route is
  unresolved, it shows NON RÉSOLU.
- **Callouts.** "Source / TAG" at the first point and "Destination / TAG" at
  the last point of the selected route. Source is cyan, destination is green
  (`--ok`, which here means the end is equipment, not "verified"). If you
  think green would read as "verified", use a hollow and filled marker pair
  instead and note it.
- **No compass.** A DXF carries no north, so none is drawn. The layout leaves
  the space empty.

### Right panel: "Détails du parcours"
The header has the title and an X that clears the selection. Rows:
- **Parcours mesuré:** `measured_path_um`.
- **Mou / règles:**
  - one row per core Rule contribution, with its label and length;
  - if there is none: "aucune règle appliquée", plus a chip "mou en % : à
    venir (M2)".
- **Longueur totale:** `required_length_um`, or NON RÉSOLU.
- **Disabled selects** with "à venir" chips: Type de câble, Connecteur,
  Cheminement.
- **Longueur standard:** a read-only checkbox, checked when the stock is
  Selected, plus "Touret {length} ({catalog})" from the core, or NON RÉSOLU.
- **Notes:** a disabled textarea with "enregistrement des notes : à venir".
- **"Trace de calcul"** (collapsible), each line a check or a cross from core
  flags:
  - Parcours calculé (measured is Some, no unresolved segments)
  - Règles appliquées (count)
  - Longueur standard vérifiée (stock Selected)
  - No error finding
- **Below it:** the existing `Breakdown`, findings and rules/audit, kept
  inside a collapsible "Formule détaillée (µm)" so nothing is lost.

With an object selected, this panel shows `ObjectPanel`. With nothing
selected, it shows `DrawingInfo` / the cable list.

### Bottom: "Takeoff câbles" panel and "Options d'export" card
- **Panel header:** title with icon, search (moved here from the top bar,
  keeping Ctrl+K), "Filtre" (live: Tous / Résolus / Non résolus), and
  "Exporter ▾" (disabled concept, M3).
- **Columns:** ☐ (row select, display only), #, Type de câble ("—", à venir),
  De, À, Longueur mesurée, Règles (core rule contributions, formatted; "—" if
  none), Longueur totale, Touret, Notes ("—").
  - De and À come from new optional DTO fields `from`/`to` on `RouteSummary`
    (`#[serde(default)]`). Fill them from `TracedRoute`'s two end tags in
    `PlanSession::list_routes` and `plan_demo`. The fixture stays valid and
    shows "—" for these columns.
- **Footer:** "N câbles | total {core total_required_resolved_um} (résolus)".
- **"Options d'export" card**, to the right of the panel, under the details
  panel: three disabled checkboxes (Takeoff CSV, Rapport détaillé PDF,
  Annotations du plan PDF) and a disabled "Tout exporter" button, with "M3 :
  exports à venir".

## Acceptance
- Screenshots at 1536x1024 and 1600x960 look like the mock-up: the same
  regions in the same places.
- Canvas share is reported for the default layout and for the collapsed one
  (at least 60 % collapsed).
- All existing render/canvas/units tests pass, with new render tests for:
  - the details panel rows with a resolved and an unresolved route
  - the concept chips
  - the De/À columns
  - the takeoff filter
  - the sidebar collapse
- Clippy (wasm demo, wasm tauri, workspace all-targets, `-D warnings`) and
  `fmt` are clean. `grep style=" src` is empty.
- Browser demo: trace 3 routes, total 87.000 m, the badge shows the core
  measured length of the selected route, and there are no console errors.
