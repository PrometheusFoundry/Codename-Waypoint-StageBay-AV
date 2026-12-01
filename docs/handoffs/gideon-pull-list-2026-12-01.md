# Handoff: pull list from the gear inventory ("liste de sortie")

- Owner: GIDEON (cloud session, thread "Generate cable lists from gear inventory")
- Date: 2026-12-01
- Status: VERIFIED in the cloud (tests, clippy, wasm32, fmt, real Tauri window on Linux, synthetic data). Windows NOT RUN.
- Objective: Mubeen uploaded the full TKNL inventory again (ProductList.csv) so CablePath can "generate the list of cables from my inventory". This is stage 1 of 2: the cables to pull per inventory product, with a check against `Owned`.

## Findings on the uploaded file (real data, read outside the repo, never committed)
- The repo's own adapter (`FAM-2026-11-18`) gives **identical** cable stock for the 2026-11-18 upload (INV-13b98959a018) and this one (INV-ff37b403de1a): 24 families, same lengths, same owned counts, 34 products without a length. Only 43 non-cable fields differ. Re-importing it is safe.
- The export has no connector or port data for devices (consoles, projectors, converters...). A device-driven cable list therefore needs an authored device-profile library (stage 2); nothing can be inferred from product names without inventing data.

## Decision (GIDEON, delegated by Mubeen 2026-12-01: "do what's best and use gideon to make the decision")
Option "Both, pull list first": build the pull list now from data the app already has; device profiles next, stacked on it, once Mubeen names the first devices to profile. Reason: the pull list is useful at once, and device connections will need it to turn connections into products to pull.

## What was built
- `crates/inventory/src/pull.rs` (pure, `PULL-2026-12-01`): `pull_list(inventory, needed)` maps the engine's summary stock lines (`catalog_revision`, exact length, piece count) to the applied inventory's products of that exact length. Per line: needed pieces, `Owned` sum, shortfall = needed − max(owned, 0). All same-length products are listed (the crew picks). Lines not from the applied inventory are kept apart with a reason: `no_inventory`, `library` (own lengths), `other_inventory` (older revision), `not_in_inventory`, `other_catalog`. No length is added or changed.
- `app-dto`: `PullListDto` (+ line, product, outside DTOs); `WorkspaceStateDto.pull_list` (`serde(default)`).
- `app-core`: the state carries the pull list of the whole cable list; `export_pull_list` writes `<project>/exports/<name>-liste-de-sortie-<stamp>.csv` (never replaces a file; empty list refused).
- `export`: `pull_list_to_csv` (BOM, CRLF, formula guard; columns Famille, Connecteur, Longueur (unit), Longueur (µm), Requis, Possédé, Manque, No produit, Produit, Statut, Révision catalogue, Règles).
- Tauri `ws_export_pull_list`; UI card "Liste de sortie" in Rapports (`apps/desktop-ui/src/pull_ui.rs`): summary chips, rows with OK / "Manque N", products, "Hors inventaire" table, CSV button.

## Decisions inside the stage
- Joined cables (ADR-0003) count each piece. Joint hardware (barrels, couplers) is not counted: no rule exists for it yet.
- Negative `Owned` (sub-rented / over-booked in the export) counts as none on hand.
- The pull list does not add validation issues (no edit to `validation.rs`), to stay clear of the revamp thread's stage 12c. A `STOCK_SHORT` warning there is a follow-up.
- Untraced and unresolved cables are not counted; the card says how many.

## Files changed
- New: crates/inventory/src/pull.rs, crates/inventory/tests/pull.rs, crates/app-core/tests/pull_list.rs, crates/export/tests/pull_list.rs, apps/desktop-ui/src/pull_ui.rs, apps/desktop-ui/tests/pull_list_ui.rs, this handoff.
- Edited: crates/inventory/src/lib.rs, crates/app-dto/src/lib.rs, crates/app-core/src/workspace.rs, crates/export/src/{lib,csv}.rs, apps/desktop-tauri/src-tauri/src/lib.rs, apps/desktop-ui/src/{api,app,components,lib,project_ui,sections}.rs.

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: VERIFIED, 518 passed, 0 failed (504 before + 14 new: inventory pull 8, app-core 2, export 2, UI 2). Tests were written with the code, not strictly before it.
- `cargo clippy --workspace --all-targets --exclude cablepath-desktop-tauri -D warnings`, wasm32 `--features tauri` clippy, `cargo fmt --check`: VERIFIED clean. The Tauri crate itself was built (debug, custom-protocol), not clippy-checked.
- Real Tauri window (trunk release UI + tauri-driver, Xvfb), synthetic venue DXF and synthetic inventory: 3 routes traced; Rapports before inventory: "Aucun inventaire appliqué · 3 câble(s) non résolu(s)", export disabled. After inventory INV-d6269f10038a and XLR3/XLR3/SDI: 5 pieces, 3 lines (SDI 25' ×1, XLR3 50' ×2, XLR3 100' ×2 from the two joined 131' runs), all OK; CSV written to `exports/Salle_710-liste-de-sortie-20261201043341.csv` with product ids and revisions. Screenshots + CSV: project files `cablepath/e2e-2026-12-01-pull-list/`.
- After merging main (stage 12c, PR #48) into this branch: 530 passed, 0 failed; clippy (workspace + wasm32) and fmt clean. `ExportMeta.validation` is empty for the pull list (no validation column).
- Shortage display ("Manque N", "N en manque") checked by SSR and unit tests only; the synthetic inventory owns enough for the E2E.

## Known issues / not run
- Windows build and run: NOT RUN.
- The real inventory file was only read by a throwaway probe outside the repo; tests use the synthetic fixture.
- 34 cable products without a length are still left out (e.g. `TL4 moteur 16'…150'`, `Speakon 4 bundle 50'`, `UG/Truecon Pvr escalier 50'`). Some look like real stock; changing the family table is a new `FAM-` version and needs Mubeen's call.

## Next step
Stage 2: device profiles. Ask Mubeen for the first devices to profile (suggest the 10 most used) and who owns the port data; then a local device-profile CSV library (ports: connector, signal, direction, count) keyed by inventory Product Id, device placement on the plan, port connections that suggest a cable family, lengths still from traced routes.
