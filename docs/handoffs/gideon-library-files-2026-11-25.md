# Handoff: cable library files and templates (revamp stage 7b, spec §8)

- Owner: GIDEON (cloud session)
- Date: 2026-11-25
- Status: VERIFIED in the cloud (tests, clippy, wasm32, real Tauri window on Linux). Windows NOT RUN.
- Objective: spec §8 library import, export and company templates (one library reused across projects); slack rules per cable type.

## Verified accomplishments
- **File format** (`app_core::library_csv`):
  - UTF-8 with BOM, CRLF line endings, RFC 4180 quoting.
  - Formula-injection guard: a leading `'` is added on write and removed on read.
  - Columns: `id,nom,categorie,fabricant,reference,description,connecteur,couleur,quantite_defaut,notes,source_longueurs,longueurs,longueurs_um,archive,revision`.
  - Lengths are written twice: in the project's display format (`longueurs`) and exactly (`longueurs_um`).
- **Reading:**
  - Uses the pull-sheet adapter's CSV reader, newly exposed as `cablepath_pullsheet::read_table`. It handles UTF-8 and Windows-1252, and finds the delimiter (`,`, `;` or TAB) from the file.
  - Columns are found by French or English name.
  - Lengths come from `longueurs_um` when that column is filled. If the text was edited so that it no longer matches the µm column, the row is refused. If the µm column is empty, the text is parsed with the project's settings, and an inexact length is refused.
- **Import, staged and all or nothing** (`ProjectWorkspace::preview_library` / `apply_library` / `cancel_library`):
  - The file is merged into a copy of the library. Types are matched by name, ignoring case: a new name is added, a changed type gets a new revision, an identical type is left unchanged.
  - Types missing from the file are kept. An import never deletes.
  - The preview lists each row's change and the fields that change, plus the kept types and every error, sorted by line. That includes unreadable rows, bad lengths and duplicate names in the file.
  - With any error, nothing can be applied.
  - Apply is refused if the file or the library changed after the preview.
  - The file is registered as a read-only source copy, unless it is already inside the project.
- **Export** (`export_library`):
  - With no path, the file goes to `<project>/exports/<project>-bibliotheque-<stamp>.csv`.
  - With an absolute `.csv` path, it is saved as a company template.
  - An existing file is never replaced: the temporary file is hard-linked and fails if the name is taken. Takeoff exports use the same helper now (refactor, same behaviour).
- **Slack per type:**
  - Slack rules were already keyed by the cable type name.
  - The Réglages slack card now lists library types first.
  - Renaming a type moves its own slack rule to the new name (next revision, same values and approval). The rename is refused, with nothing changed, if the new name already has a rule.
  - The library table has a "Mou" column: the type's own rule, otherwise the default rule, and it says when a rule is not approved.
- **Desktop commands:** Tauri `ws_preview_library`, `ws_apply_library`, `ws_cancel_library`, `ws_export_library`.
- **UI:** the "Importer, exporter, modèles" card in the Bibliothèque section has a path field and the buttons "Charger / importer", "Enregistrer comme modèle" and "Exporter (dossier du projet)". It shows the review table (summary, rows, kept types, errors) with Appliquer / Annuler.

## Decisions
- A company template is a library file kept outside the project: there is no second storage. This keeps the app local, gives one format for exports and templates, and lets people version templates in their own shared folder.
- Types are matched by name, not by id: ids are per project, and a template comes from another project.
- Not done: the "default source/destination rules" in the spec. It is unclear what they should do, and they need a decision before anything is built. Default quantity is stored and exported but not yet used by the calculation.

## Files changed
- crates/pullsheet/src/lib.rs (`read_table`)
- crates/app-core/src/{lib,library,library_csv (new),rules,workspace}.rs, crates/app-core/tests/library_files.rs (new)
- crates/app-dto/src/lib.rs
- apps/desktop-tauri/src-tauri/src/lib.rs
- apps/desktop-ui/src/{api,app,library_ui,sections}.rs, style.css, tests/library_ui.rs

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: VERIFIED. 438 passed, 0 failed (9 new). The new tests cover:
  - export columns, formula guard, never overwrite;
  - a template loaded into another project with field-for-field equality, then reopened;
  - a re-import with nothing changed cannot be applied;
  - edited text against µm (refused), and cleared µm (applied, r2);
  - every bad row listed, nothing staged;
  - a changed file or library after the preview (refused);
  - a slack rule following a rename, and the conflicting rename refused;
  - UI review render, the slack text, and the command arguments.
- clippy `-D warnings` (workspace and wasm32 `--features tauri`) and fmt: VERIFIED clean.
- Real Tauri window, synthetic data only:
  - In project A, SDI 12G was saved as the template `modele-tknl.csv`. A relative path was refused, a second save to the same path was refused ("existe déjà"), and the export to the project's folder worked.
  - In project B, which had XLR3, loading the template showed "1 nouveau · 1 gardé tel quel" and nothing changed until Appliquer. After applying there were 2 types.
  - Loading again showed "1 inchangé" with Appliquer disabled.
  - A broken file listed 3 errors (lines 3, 4, 5) with Appliquer disabled.
  - The slack card offered XLR3 and SDI 12G.
  - Reopening B gave the same 2 types, with no alerts.
  - Screenshots are in project files under `cablepath/e2e-2026-11-25-library-files/`.
- Windows: NOT RUN.

## Next actions
Decide what the spec means by "default source/destination rules" and how default quantity should be used. Then move on to the pull sheet manager (§9), live takeoff (§10), validation and persistence/recovery.
