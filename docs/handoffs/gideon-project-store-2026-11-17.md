# Handoff: GIDEON, M1.2 project store (first increment)

- **Owner:** GIDEON (orchestrator, PC session), working directly with no sub-agents
- **Date:** 2026-11-17
- **Branch:** `feat/project-store`, from PR #4 head `f4ec332` (`claude/project-thread-2jg8q9`)
- **Status:** VERIFIED for the scope below (synthetic data only). M1.2 as a whole is PARTIALLY VERIFIED.

## Scope

The scope is the first increment of roadmap M1.2: a local project folder plus a versioned SQLite store, saving and loading the synthetic routes with nothing lost.

- `ProjectStore::create(dir)` makes `dir/` (for example `project.cablepath/`) and `dir/data/project.sqlite`. It refuses any existing path.
- `ProjectStore::open(dir)` refuses a missing project. It applies any pending migrations, and it refuses a database whose schema version is newer than the app knows. It never writes to such a database.
- `save(&[StoredRoute])` replaces the stored routes in one transaction, so all of it is written or none of it.
- `load()` returns the routes in saved order.
- `StoredRoute` holds a label, a domain `Route` (segments that are measured in µm, or unresolved with a reason and a source reference), the `RoutingRule`s (kind, µm, approval by and date or pending, revision) and a `StockCatalog` (revision and lengths).

## Files changed

| Path | Purpose |
|---|---|
| `crates/project-store/Cargo.toml` | New crate. Depends on `cablepath-domain` and `rusqlite` (`bundled`). `cablepath-app-core` is a dev-dependency, used for the synthetic data. |
| `crates/project-store/src/lib.rs` | The store, the migrations and the domain mapping |
| `crates/project-store/tests/store.rs` | 9 behaviour tests, using temp dirs and synthetic data only |
| `crates/app-core/src/lib.rs` | Made `SyntheticRoute` and its fields public, and added `SyntheticProject::routes()`. Behaviour is unchanged. |
| `Cargo.toml`, `Cargo.lock` | Added the workspace member and rusqlite |

## Decisions

- **Schema v1** has four `STRICT` tables: `routes`, `segments`, `rules` and `catalog_lengths`, plus `schema_migrations(version, name, applied_at)`.
  - Migrations are an ordered, append-only list. Each one runs in its own transaction, together with its `schema_migrations` row.
  - Lengths are `INTEGER` µm with `CHECK (>= 0)`. Nothing is stored as a float. A test round-trips 2^53+1 µm and `i64::MAX` exactly.
  - A segment must be either measured or unresolved, never both and never neither. The CHECK constraint enforces this, and loading reports a violation as `Corrupt`.
  - Approval is stored as `approved_by` and `approved_date`, both NULL for pending. A CHECK constraint forbids a half-recorded approval.
  - IDs are the domain's stable string IDs. Rule and segment IDs are unique per route: the primary key is `(route_id, id)`, because R-001 and R-002 both use rule `V1`.
- **Catalogs are stored per route.** Two routes can share a catalog revision, and nothing yet checks that a shared revision has identical lengths. Normalising catalogs belongs with M1.4, the versioned cable catalog.
- **Save replaces the whole project.** That is simple and atomic. Incremental edits and history arrive with M1.5 (immutable revisions and audit).
- The `project.json` file from plan §9 is not created yet. YAGNI: nothing reads it so far.
- `PRAGMA foreign_keys = ON` is set on every connection, so deleting a route cascades to its child rows.

## Dependency record: `rusqlite` 0.43.0 (+ `libsqlite3-sys` 0.40.0, SQLite 3.54.1)

| Item | Value |
|---|---|
| Purpose | Local SQLite access for the project file |
| License | rusqlite and libsqlite3-sys are MIT. SQLite itself is public domain. |
| Offline behaviour | The `bundled` feature compiles SQLite from vendored C source (`sqlite3.c`). There are no network calls and no system SQLite at runtime. Fetching the crates needs crates.io once, at dev time only. |
| Build cost | It needs the MSVC C compiler, which is already required by Tauri. MSRV is 1.89; the PC has rustc 1.100. |
| Maintenance | It is actively maintained (github.com/rusqlite/rusqlite). Minor versions bump often. Pin and update deliberately. |
| Transitive | `hashlink`, `fallible-iterator`, `fallible-streaming-iterator`, plus `cc`, `pkg-config` and `vcpkg` at build time. `sqlite-wasm-rs` appears in Cargo.lock but is compiled only for wasm32. |

## Checks and outcomes (PC, Windows, rustc and clippy 1.100.0)

| Check | Result |
|---|---|
| RED: `cargo test -p cablepath-project-store` against the `unimplemented!()` stub | 0 passed, 9 failed (as expected) |
| GREEN: same command after implementation | 9 passed, 0 failed |
| `cargo fmt --check` | VERIFIED, exit 0 |
| `cargo clippy --workspace --exclude cablepath-desktop-tauri --all-targets -- -D warnings` | VERIFIED, exit 0. One cargo warning that predates this work: an unused `serde_json` dependency in `crates/app-dto/Cargo.toml`. |
| `cargo test --workspace --exclude cablepath-desktop-tauri` | VERIFIED. domain 3+30, app-core 5, app-dto 6, desktop-ui 23, project-store 9 (76 passed, 0 failed) |
| Tauri crate build and tests | NOT RUN, excluded by scope |
| Independent review (CRITIC) | NOT RUN |

The tests cover:
- exact round trip of the 3 synthetic routes
- the unresolved segment and the pending rule surviving a round trip
- extreme integers surviving without loss
- refusing a newer schema
- a failed save (duplicate segment ID partway through) rolling back, with the previous save intact before and after reopening
- migrations being idempotent across 3 reopens, leaving exactly one `schema_migrations` row
- create and open guards
- the folder layout
- an empty project loading as empty

## Known issues and limits

- Nothing is wired into the app yet. `SyntheticProject` is still the only `ProjectSource`, and there is no Tauri command for save or open.
- There is no locking against two processes opening the same project.
- `create` leaves a partial folder behind if creating the database fails after the directory has been made.
- Catalog revision consistency across routes is not enforced (see Decisions).
- There are no project metadata (name, venue) or source-file tables yet. Those are M1.3 and M1.4.
- Memory: compiling on this PC needs about 3 GB of free commit memory. At 0.85 GB free, rustc failed with os error 1455.

## Next step

1. A CRITIC review of this branch, then a draft PR. The coordinator opens it.
2. Then add a `ProjectSource` implementation backed by `ProjectStore`, plus the Tauri commands `open_project` and `save_project`. After that comes M1.3: source registration with SHA-256 hashes, with originals never modified.

## Agents, models, skills

- Agents: none invoked. All of the work was done by the GIDEON session itself.
- NVIDIA: not used.
- Skills: none invoked through the Skill tool. TDD discipline (RED, then GREEN) was followed manually.
