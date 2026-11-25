# Handoff: cable library (revamp stage 7a, spec §8)

- Owner: GIDEON (cloud session)
- Date: 2026-11-25
- Status: VERIFIED in the cloud (tests, clippy, wasm32, real Tauri window on Linux). Windows NOT RUN.
- Objective: spec §8, a project cable library. Cable types carry their standard lengths, so the engine uses the library instead of hardcoded types or lengths.

## Verified accomplishments
- **Migration 8** (with the existing backup before migrate):
  - `cable_types`: `type_id` unique; `name` unique, ignoring case; category, manufacturer, part number, description, connector; colour CHECK `#rrggbb`; default quantity 1..999; notes; stock `own|inventory`; archived; revision ≥ 1.
  - `cable_type_lengths`: µm, > 0 and ≤ 2^53.
  - Append-only `cable_type_history`: one row per (type, revision), with triggers that refuse UPDATE and DELETE.
  - `workspace.next_type_number`: ids `CT-nnn` are never reused.
- **Core** (`app_core::library`):
  - `CableLibrary` operations: create, update (revision +1; a rename carries over to the routes using the type), duplicate (`<nom> (copie)`, `(copie 2)`…), archive and restore.
  - Lengths are typed as text separated by `;` or line breaks, and parsed with the project's measurement settings (ADR-0004). A length that is not exact or is ≤ 0 is refused, never rounded. `7,62 m` works because a comma can be a decimal separator.
  - `catalog()` gives a type with `own` stock its own lengths, with catalog revision `LIB-CT-nnn-r<rev>`, which is recorded in the result.
  - A type with `inventory` stock uses the applied inventory's family of the same name. Without one, the route stays unresolved (`STOCK_CATALOG_MISSING`).
  - A route whose type is not in the library still uses the inventory family, as before the library existed, so existing projects are unchanged.
  - An archived type can't be assigned to more routes. Routes that already use it keep it and are still calculated.
- **Desktop commands:** Tauri `ws_create_cable_type`, `ws_update_cable_type`, `ws_duplicate_cable_type`, `ws_archive_cable_type`. `WorkspaceStateDto.library` lists each type with the lengths it uses now, its catalog revision and its number of routes.
- **UI:**
  - New "Bibliothèque de câbles" section (sidebar and top tab). It has a table with colour, id, name, category, connector, maker and part, standard lengths in the project format, cable count and revision; the catalog revision shows on hover.
  - Search covers name, id, category, connector, maker and part number. There is also a category filter and an "Afficher les archivés" toggle.
  - Rows have Modifier, Dupliquer and Archiver/Restaurer.
  - Edit form with core errors shown inline.
  - In the route details, the "Type de câble" select lists active library types first ("· bibliothèque"), then inventory families that no library type shadows. An archived current type shows "(archivé)".
  - The connector chip says whether the connector comes from the "bibliothèque" or the "famille".
  - A library alone (no inventory) is enough to choose a type.

## Decisions
- The library is per project (saved in the `.cablepath` file). Company templates and CSV import/export are the next stage (7b). Nothing here reaches the network.
- Every edit, including an archive, bumps the revision, so a result always names the exact library state it used.
- Archiving was chosen over deleting: routes keep their evidence.
- Not yet stored: slack rules per type (the per-family slack policies still apply by name), default source/destination rules, and project-specific availability. They are listed as remaining work below.

## Files changed
- crates/project-store/src/{lib,workspace}.rs, crates/project-store/tests/workspace.rs
- crates/app-dto/src/lib.rs
- crates/app-core/src/{lib,library (new),plan,workspace}.rs, crates/app-core/tests/cable_library.rs (new)
- apps/desktop-tauri/src-tauri/src/lib.rs
- apps/desktop-ui/src/{api,app,details,inventory,lib,library_ui (new),project_ui,shell,workspace_state}.rs, style.css
- apps/desktop-ui/tests/{library_ui (new),render}.rs

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: VERIFIED. 429 passed, 0 failed (10 new). The new tests cover:
  - the store round trip;
  - each revision kept once in the history;
  - case-insensitive unique names;
  - bad colours and zero lengths refused;
  - the core flow: bad inputs, comma decimal, LIB revision, rename, inventory-backed type, duplicate, archive, reopen;
  - UI helpers and rendering;
  - the route select with library types and with archived types.
- clippy `-D warnings` (workspace), `cargo fmt`, wasm32 clippy (`--features tauri`): VERIFIED clean.
- Real Tauri window (synthetic scratch arc DXF, not committed):
  - C-001 measured `21' 3 15/16"↑` and NON RÉSOLU with no type.
  - The lengths `25'; abc` were refused with "unité inconnue « abc »".
  - SDI 12G created as CT-001 with `25'; 50'; 100'`. Assigned to C-001: `Touret 25' 0" (LIB-CT-001-r1)`, connector BNC (bibliothèque).
  - Lengths edited to `10'; 200'`: `Touret 200' 0" (LIB-CT-001-r2)`.
  - Duplicate gave CT-002 "SDI 12G (copie)"; searching "copie" showed only that row.
  - After archiving CT-001: hidden by default, C-001 still calculated (r3), and the select showed "SDI 12G (archivé)".
  - Reopening the project restored everything, with no alerts.
  - Screenshots are in project files under `cablepath/e2e-2026-11-25-cable-library/`.
- Windows: NOT RUN.

## Known issues
- In the narrow details panel, the "· bibliothèque" suffix of an option is cut off. It is still readable in the open list.
- An error in the form stays visible until the next save attempt.

## Next actions
Stage 7b: library CSV import (staged and reviewed through a diff, like the inventory) and export, then company templates (a library file reused across projects). After that: slack rules and default quantity per type in the calculation, the pull sheet manager (§9), and the live takeoff (§10).
