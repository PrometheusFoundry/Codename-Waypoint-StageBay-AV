# Handoff: GIDEON, store hardening (CRITIC findings F1 to F6)

- **Owner:** GIDEON (orchestrator, PC session), working directly with no sub-agents
- **Date:** 2026-11-17
- **Input:** `docs/handoffs/critic-project-stack-review-2026-11-17.md` (CRITIC, read-only review of PRs #5 to #8)
- **Branch:** `feat/store-hardening`, on top of 3db6c3f. Pushed under Mubeen's standing auto-push rule for feature branches.
- **Status:** VERIFIED for F1, F2, F3 (except the race), F5 and F6. PARTIALLY VERIFIED for F3's race handling and F4's cleanup (see the table). Synthetic data and temp folders only.

## Fixes

| ID | Fix | Where |
|---|---|---|
| F1 | **Lossless store.** Append-only **migration 3** rebuilds `routes`, `segments`, `rules` and `catalog_lengths`. Changes: surrogate `pk` and `route_pk` keys with `PRIMARY KEY (route_pk, position)`; ids become plain indexed columns; the `>= 0` CHECKs are dropped; `catalog_revision` is nullable. Structural CHECKs stay: measured XOR unresolved, approval both-or-neither, the `kind` enum, and the `synthetic` flag and revision ranges. `StoredRoute.catalog` is now `Option<StockCatalog>`, so `None` round-trips and an empty revision `""` stays distinct from a missing catalog. Data moves through v2 → v3 by an INSERT…SELECT inside the same transaction. | `crates/project-store` |
| F2 | **One round trip.** A new `ProjectSnapshotDto { routes, results }` (app-dto) and `app_core::snapshot()`. The Tauri commands `create_project`, `open_project` and `save_synthetic_demo`, plus the new `project_snapshot`, return the whole snapshot. `switch_to` builds the snapshot before swapping the source, so a failure leaves the previous project active on both sides. The UI pairs routes and results with `entries_from_snapshot`, where a count or id mismatch is an error. The toolbar is disabled while a call is in flight, and repeat clicks are ignored. | app-dto, app-core, Tauri `lib.rs`, desktop-ui |
| F3 | **Identify, back up, lock.** New projects get `PRAGMA application_id = 0x43504156` ("CPAV"). `open` identifies the file with reads only: our id, or an unmarked file that has `schema_migrations` (projects from before v3). Anything else is `NotAProject`, and the file stays byte-for-byte untouched. Pending migrations run in one `BEGIN IMMEDIATE` transaction. The version is re-read inside it, and the file is copied to `project.sqlite.v<N>.bak` (never overwriting an earlier backup) before anything is written. `schema_migrations` is no longer created on `open`. | `crates/project-store` |
| F4 | **Create.** The parent folder must exist (`ParentMissing`). `create_dir` is atomic (`AlreadyExists`, with nothing touched). On any later error, the folder this call created is removed. `save_synthetic_demo` also removes its folder if the save or reload fails. | project-store, app-core |
| F5 | **Typed path survives errors.** The path signal lives in `App`. The toolbar is no longer rebuilt when the error or active path changes; those are read reactively inside it. | desktop-ui |
| F6 | **Paths.** `.cablepath` is matched case-insensitively. Paths must be absolute. UNC (`\\server`, `//server`), verbatim `\\?\` and `..` are refused before the disk is touched. | app-core |

## Checks (PC, Windows, rustc and clippy 1.100.0, about 4.8 GB of commit memory free)

| Check | Result |
|---|---|
| RED, project-store (stubs: `Option` catalog, new error variants, old behaviour) | 6 failed of 18: lossless round trip, application_id, foreign file, backup, missing parent, v1 application_id |
| GREEN, project-store | 18 of 18 |
| RED, app-core (snapshot stub, old path check) | 3 failed of 11: case-insensitive extension, bad paths, snapshot |
| GREEN, app-core | 11 + 5 |
| RED, desktop-ui (stubs for `parse_snapshot` and `entries_from_snapshot`; new toolbar signature without `disabled` or `value`) | 4 failed of 33 |
| GREEN, desktop-ui | 33 of 33 |
| Tests that passed even against the stubs (kept as guards) | v2 → v3 data preserved; empty folder refused and left alone; real forced rollback (trigger raises ABORT on the third route); domain flags stored SEGMENT_DUPLICATE, RULE_DUPLICATE, NEGATIVE_LENGTH and STOCK_CATALOG_MISSING; the demo into a missing parent creates nothing; snapshot mismatch is an error |
| `cargo fmt --check` | VERIFIED, exit 0 |
| `cargo clippy --workspace --exclude cablepath-desktop-tauri --all-targets -- -D warnings` | VERIFIED. The only output is the old manifest warning (unused `serde_json` in app-dto). |
| `cargo clippy -p cablepath-desktop-ui --no-default-features --features tauri --target wasm32-unknown-unknown -- -D warnings` | VERIFIED |
| `cargo clippy -p cablepath-desktop-tauri -- -D warnings` | VERIFIED |
| `cargo test --workspace --exclude cablepath-desktop-tauri -j 2` | VERIFIED. **106 passed**: domain 3+30, app-core 5+11, app-dto 6, desktop-ui 33, project-store 18 |
| `trunk build --release --no-default-features --features tauri`, `cargo build -p cablepath-desktop-tauri` | VERIFIED |
| **Live window** (debug build, driven over WebView2's local CDP port) | VERIFIED. The synthetic banner shows at start-up. `...\demo.txt` is refused with an error, the **typed text stays** in the field and the buttons re-enable (screenshot `Downloads\cablepath-hardening-error.png`). Save synthetic demo, then Open project: the active path is shown, the banner stays, and R-001 shows **25.900 m with 30.000 m stock (CAT-2026-01)** (`Downloads\cablepath-hardening.png`). The app was left open for Mubeen afterwards. |
| F3 race: two processes migrating at once | NOT RUN (no concurrency test; `BEGIN IMMEDIATE` and the re-read are in place, checked by reading) |
| F4 cleanup after a failure partway through `create` | PARTIALLY VERIFIED: the code path is in place; there is no way to force that failure in a test today |
| `cargo tauri build` (release installers) | NOT RUN |
| Independent re-review | NOT RUN |

## Decisions

- **Duplicate route ids are allowed in the store** (F1). The routes surface in `list_routes` with the same id, and `calculate_route(id)` returns the first match. The UI pairs by position from the snapshot, so it shows each route's own result, but selection in `RouteList` is by id. That is a follow-up (see F12).
- An empty `catalog_lengths` list under a NULL revision loads as `None`. Lengths under a NULL revision are `Corrupt`, because that cannot be written through the API.

## Follow-ups (not done here)

- F7: async commands (`#[tauri::command(async)]` + `spawn_blocking`).
- F8: `save` replaces everything and has no history. There is now a doc comment; real revisions come in M1.5.
- F9: map `AppError::Store` to stable messages a user can read; raw SQLite text still reaches the UI.
- F10: `.vscode` assumes `-j 2` and doesn't document its prerequisites (trunk, the wasm32 target, tauri-cli).
- F11: no project lock; dev-dependency cycle (project-store tests → app-core).
- **F12 (new):** routes with duplicate ids should get distinct selection keys in the UI (select by position, not id).

## Agents, models, skills

- Agents: none invoked by this session. The CRITIC review was run and recorded by the cloud session.
- NVIDIA: not used.
- Skills: none invoked through the Skill tool. TDD (RED, then GREEN) was followed manually for each crate.
