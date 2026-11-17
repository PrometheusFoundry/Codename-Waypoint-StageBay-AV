# CRITIC review of the project stack (PRs #5-#8)

- **Task:** independent review of the project store, VS Code workspace, store wiring and project toolbar.
- **Owner:** CRITIC subagent (read-only), invoked by GIDEON in the cloud session on 2026-11-17. Recorded by GIDEON, because CRITIC cannot write files.
- **Head reviewed:** 315d546 (feat/project-ui). **Method:** source reading only; CRITIC ran nothing.
- **Independence limit:** the same model family wrote and reviewed this code.
- **Status:** PASS WITH FINDINGS. 0 blocking, 5 important, 6 minor. F1-F5 PARTIALLY VERIFIED by reading; F6-F11 UNVERIFIED at runtime.

## Findings

| ID | Sev. | Where | Failure scenario | Fix |
|---|---|---|---|---|
| F1 | Important | project-store schema, `save`, `insert_route` | The store refuses input the domain is designed to flag: duplicate segment/rule/route ids (PKs), negative lengths (`>= 0` CHECKs), a missing catalog (non-optional, loads back as an invented empty revision ""). `save()` fails with a raw SQLite constraint error, so flagged input cannot be staged for review. | Keep only structural CHECKs (measured XOR unresolved, approval both-or-neither, `kind` enum). Surrogate key + `UNIQUE(route_id, position)`, ids as plain indexed columns. Optional catalog that round-trips `None`. Via an append-only migration 3. |
| F2 | Important | desktop-ui `on_action`, `load_entries` | Backend switches project, then the UI calls `calculate_route` per route. A later failure leaves the backend on the new project and the UI on the old one; route ids repeat across projects (R-001), so wrong results can show under the old label. Two quick clicks interleave. | Switch commands return summaries and results together (or a generation token checked by `calculate_route`); disable the toolbar while busy; re-fetch on failure. |
| F3 | Important | project-store `connect`, `open` | `open` writes before checking: `CREATE TABLE IF NOT EXISTS schema_migrations` lands in a foreign SQLite file. Migrations run silently with no backup. The version is read outside the migration transaction (deferred), so two processes race. | Identify the file first (`PRAGMA application_id`/`user_version`) and refuse foreign databases; back up `project.sqlite` before a pending migration; `BEGIN IMMEDIATE` and re-read the version inside it. |
| F4 | Important | project-store `create`, app-core `save_synthetic_demo` | `exists()` then `create_dir_all` is a TOCTOU race and silently creates missing parents. A failed open/migrate/save leaves a half-made folder; the retry then gets `AlreadyExists`. | Require an existing parent; atomic `create_dir`; on any later error remove only what this call created (or build in a temp sibling and rename). |
| F5 | Important | desktop-ui toolbar | The toolbar is rebuilt when the error signal changes, resetting the path input, so the user must retype after an error. | Own the path signal in `App`; read error/active reactively inside the view so the input node persists. |
| F6 | Minor | app-core `check_project_path` | Extension check is case-sensitive (`Venue.CablePath` refused); relative, UNC (`\\server\share`) and `..` paths accepted. UNC conflicts with local/offline. | `eq_ignore_ascii_case`; require absolute; refuse UNC/`\\?\` and `..`. |
| F7 | Minor | Tauri commands | Sync commands run on the main thread; SQLite work freezes the window on large projects. | `#[tauri::command(async)]` + `spawn_blocking`. |
| F8 | Minor | project-store `save` | Delete-and-reinsert has no home for revisions or override history. Fine for demo use only. | Doc warning on `save`; real revisions in M1.5. |
| F9 | Minor | `AppError::Store` display | Raw rusqlite messages and schema names reach the UI. | Map to stable user-readable variants. |
| F10 | Minor | `.vscode/` | `-j 2` hardcoded for one low-memory PC; rust-analyzer still loads the Tauri crate (errors on a clean clone without `dist`); prerequisites (trunk, wasm32 target, tauri-cli) undocumented. | Make `-j` an input or note; document first-run steps. |
| F11 | Minor | StoreProject, crate deps | Project is an in-memory snapshot with no lock; app-core depends on project-store while project-store dev-depends on app-core. | Later: move synthetic fixtures to a test-support crate. |

## Found correct (by reading)
Migration atomicity per step; newer-schema refusal before any migration; migration 2 default `synthetic = 0` (never claims sample data); save atomicity; round-trip fidelity (i64 extremes, empty strings vs NULL, ordering, revision range check); typed create/open errors; Tauri builds the new source before swapping it in; `permissions: []` and strict CSP unchanged; rusqlite bundled and offline; demo build hides the toolbar; banner from stored flags.

## Not checkable by CRITIC
Test/clippy runs; concurrency repros (F3c, F4); F2/F5 in a live window; main-thread blocking; Windows odd paths (reserved names, long paths, UNC); installers; ui-contract.md conformance (not read); crates.io licence check.
