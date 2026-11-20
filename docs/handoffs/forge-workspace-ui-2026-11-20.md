# FORGE handoff: DT-021 workspace UI (project, import, trace, notes, slack, export, pull sheet)

- **Owner:** FORGE (Sonnet), assigned by GIDEON. **Date:** 2026-11-20.
- **Branch:** `feat/workspace-ui` (from `claude/project-thread-8wvmeg`, merged with a7a3f49). Not pushed.
- **Status:** PARTIALLY VERIFIED (automated tests, clippy native + both wasm builds pass; the Tauri window was not
  driven by hand and no screenshot exists, see Not run).

## Scope

Leptos UI and `invoke` glue for the saved-project flow (`ws_*` commands). Nothing changed in `crates/domain`,
`project-store`, `export`, `app-core`, `app-dto` or the Tauri crate.

1. **Project:** "Nouveau projet" / "Ouvrir" now call `ws_create` / `ws_open` (absolute `.cablepath` path typed, as before).
   The top bar shows the project folder name and "Enregistré dans le projet". With a project open every action uses
   `ws_*`; with none open the old `open_dxf` / `trace_plan_route` / demo commands still work. "Enregistrer la démo"
   keeps the old command and leaves the open project (`ws_close`). The state is restored on a window reload (`ws_state`).
2. **Import drawing:** path + checkbox "Copier dans le projet" (default on) -> `ws_import_drawing`. Drawing name,
   opening `notices` (amber) and `unrestored` routes (id, reason, "Retirer" -> `ws_remove_route`) are always shown in the
   command strip (never collapsed).
3. **Trace / undo / delete:** trace -> `ws_trace`, undo -> `ws_undo`; "Supprimer le câble" in route details with an
   inline Confirmer / Annuler (no `confirm()`).
4. **Notes:** editable field in route details, saved on blur or Enter (`ws_set_notes`, never dropped while another call is
   in flight); takeoff Notes column shows `RouteSummary.notes`. Cable type select -> `ws_set_cable_type`.
5. **Inventory:** preview / apply / cancel use `ws_preview_inventory` / `ws_apply_inventory` / `ws_cancel_inventory`
   when a project is open; the card text says the file is copied into the project.
6. **Slack (Réglages):** policy table (default + per family, %, min, max in ft-in, approval or "en attente d'approbation",
   revision) and a form (family select = "Défaut" + applied inventory families, % with French comma, min/max in ft-in with a
   live "= N µm" echo, approver + date prefilled from the JS clock). Save -> `ws_set_slack`, Supprimer -> `ws_remove_slack`.
7. **Joined cables:** `STOCK_JOINED` is an amber warning with the core message in route details; the "mou en % : à venir"
   chip is gone (the slack is a normal Rule contribution row).
8. **Export:** CSV / Excel / PDF buttons (Rapports card and the panel under the takeoff; "Exporter" in the takeoff header and
   the sidebar quick action open Rapports). Shows path, size, "N câbles, M non résolus" and a warning when M > 0.
   Disabled with the reason when no project or no drawing.
9. **Pull sheet (GIDEON addendum):** "Feuille de tirage" card in Réglages with the staged review (revision, encoding,
   delimiter, detected mapping with header names and "reconnues automatiquement" or warning, row count, issues, added /
   changed / removed ids, "tracés absents de la feuille : conservés"), Appliquer / Annuler. Untraced lines show
   "non tracé" (or "non restauré") in the cable list and takeoff instead of any length, plus a "Longueur feuille" column
   (evidence text only). "Tracer ce câble" in route details puts the canvas in route mode with a banner (and an
   "Annuler le tracé" button); Terminer calls `ws_trace_planned(cableId, picks)`.
10. **STOCK_CATALOG_MISSING (addendum):** next to the type select: "Choisissez le type de câble" (with the hint to apply an
    inventory first when none is applied).

The cable list in project mode is `WorkspaceStateDto.cable_list`.

## Files

- Added: `apps/desktop-ui/src/project_ui.rs`, `apps/desktop-ui/tests/workspace_ui.rs`, this handoff.
- Edited (desktop-ui): `src/{api,app,components,details,format,icons,inventory,lib,plan_demo,sections,shell,takeoff}.rs`,
  `style.css`, `tests/render.rs`.
- Edited elsewhere: none. (`tests/render.rs`: `RouteEntry` / `RouteSummary` literals got the new fields; one test's
  literal expectations changed on purpose: notes are now a real disabled field without a project, the slack "à venir (M2)"
  chip no longer exists.)

## Decisions

- **`parse_feet_inches` rounds a half micrometre up.** 1/16 in is 1 587,5 µm, so odd sixteenths cannot be whole µm.
  Rejecting them would refuse common values, so the result is rounded up (never shortened) and the form echoes the exact µm
  next to the field. Everything else is exact (1 ft = 304 800 µm, 1 in = 25 400 µm). Ambiguous input (bare number, decimal
  feet with inches, 12 in or more beside feet, negative, stray text) is refused with a French message. Bare `0` is accepted.
- **Percent:** 0 to 100 %, at most two decimals (1 basis point), comma or dot, optional `%`.
- **Approval is all-or-nothing:** both approver and date, or neither (then "en attente d'approbation"). Date format `AAAA-MM-JJ`.
- **`ProjectCtl`** (new, in `project_ui.rs`) carries the signals and callbacks of the project screens, always present in the
  Tauri build (`open` false when no project) and absent in the browser demo, so the demo keeps its disabled "à venir" parts.
- Editing a stored slack min/max that is not a multiple of 1/16 in shows the rounded-up value and a warning, because such a
  value cannot be typed exactly.
- Pull sheet column-mapping override UI: **skipped** (optional in the brief). The preview is always requested with
  `mapping: null`; the detected mapping is displayed.
- After `ws_trace` the newest cable is selected; after `ws_trace_planned` the sheet cable id is selected.
- Export is enabled only when a drawing is imported (`plan` is set), even though the backend can export a sheet-only list.

## Checks and outcomes

- `cargo test --workspace --exclude cablepath-desktop-tauri`: VERIFIED, 325 passed, 0 failed
  (desktop-ui: render 82, workspace_ui 18, canvas 7, units 6).
- `cargo clippy --workspace --all-targets -- -D warnings`: VERIFIED, clean (includes the Tauri crate; an empty
  `apps/desktop-ui/dist` was created for the run and removed).
- `cargo clippy -p cablepath-desktop-ui --target wasm32-unknown-unknown -- -D warnings` (demo): VERIFIED, clean.
- `cargo clippy -p cablepath-desktop-ui --no-default-features --features tauri --target wasm32-unknown-unknown -- -D warnings`: VERIFIED, clean.
- `cargo fmt --all --check`: VERIFIED, clean.
- `grep 'style="'` in `apps/desktop-ui/src` and `index.html`: none (existing `style:` CSSOM directives untouched).

## Known issues / risks

- The Tauri-feature `App` (`app.rs`) compiles and is clippy-clean but has no test: the window flow is unverified.
  Likely spots to check by hand: focus loss after Enter in the notes field; the screen rebuild after each command
  (typed text in the path fields is kept because the signals live outside the rebuild); the "Tracer ce câble" banner.
- `busy` drops a second click silently while a command is running (existing behaviour of the other buttons).
- The command strip can grow (notices + unrestored list); it scrolls at 14 rem.
- `ws_close` followed by `SaveDemo`/old flow refreshes the inventory from the old state; not exercised.
- The date prefill uses the local JS date (the backend only stores the text).
- Backend notes: none found. (`export` still prints ft-in rounded up without the arrow marker, as in the DT-020 handoff.)

## Not run

- Manual run of the Tauri window and a click-through of the whole flow; Excel / PDF viewer opening of exports.
- trunk build and Playwright screenshots: NOT RUN. trunk is not installed; `cargo install trunk --locked --version 0.22.0`
  did not finish within the time given and was stopped (it also needs a wasm-bindgen download). The `wasm32-unknown-unknown`
  target was added and clippy ran for both feature sets. No screenshots were taken.

## Exact next step

GIDEON: build the Tauri app on the PC (`trunk build --release --no-default-features --features tauri` then the Tauri
build), create a project, import a synthetic DXF, apply an inventory, set a slack policy, trace, add a note, import a
synthetic pull sheet, trace a sheet line, export CSV / XLSX / PDF, and record the result.
