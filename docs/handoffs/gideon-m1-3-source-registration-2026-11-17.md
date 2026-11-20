# Handoff: M1.3 source registration (GIDEON, cloud)

- **Owner:** GIDEON (cloud session) · **Date:** 2026-11-17
- **Branch:** `feat/source-registration`, stacked on `feat/ui-polish-fr` (PR #12)
- **Status:** PARTIALLY VERIFIED (store and app layer done and tested; no Tauri command or UI yet)

## Scope
Plan step "Create project and register sources": fingerprint originals with
SHA-256, copy or link policy, never modify originals (data dictionary: SourceFile).

## Decisions
- **Stable id from content:** `SRC-` + first 12 hex of the SHA-256. The same bytes
  register once; a second registration returns the first record (`newly_registered = false`)
  and copies nothing.
- **Copy:** `sources/originals/<id>/<original name>`, written to `.partial`, hashed in
  the same read pass, the copy re-hashed on disk, renamed, then made read-only. Any
  failure removes only that `<id>` folder.
- **Link:** the absolute path is recorded; `verify_source` re-hashes and reports
  `Matches`, `Changed { found_sha256 }` or `Missing`. Never silently refreshed.
- **Refused before any write:** relative paths, missing files, folders, and files inside
  the project folder.
- **Append-only:** migration 4 adds `source_files` with UNIQUE id and sha256, a
  copy/stored_path CHECK, and triggers that abort any UPDATE or DELETE.
  `registered_at` is UTC from SQLite.
- Media type from the extension only (dxf, dwg, pdf, csv, xlsx, xls, txt, else
  octet-stream); content is never interpreted.
- The policy is chosen per registration. The brief leaves a project-wide default
  open (brief §open questions); the UI can set a default later.
- App layer: `register_source(project, file, copy)` and `list_sources(project)` in
  `cablepath-app-core`, returning `SourceFileDto` (app-dto, `stored_path` is a
  required key). French error text for the 4 new store errors.

## Dependency
`sha2 = "0.10.9"` (RustCrypto). Purpose: SHA-256 of originals. License MIT OR
Apache-2.0. Pure Rust, no I/O, no network, works offline. Its sub-crates
(digest, block-buffer, generic-array, typenum, cpufeatures) were already in
`Cargo.lock` through other dependencies. Maintenance: widely used, low churn.

## Files
- `crates/project-store/src/sources.rs` (new), `src/lib.rs` (migration 4, errors, `dir` field), `Cargo.toml`
- `crates/project-store/tests/sources.rs` (new, 10 tests; written first and seen failing to compile)
- `crates/app-dto/src/lib.rs` (`SourceFileDto`, generic `required_option`), `tests/dto.rs` (+1)
- `crates/app-core/src/lib.rs` (`register_source`, `list_sources`, French messages), `tests/store_project.rs` (+1)
- `docs/roadmap.md` (M1.3 status)

## Checks
| Check | Result |
|---|---|
| `cargo test --workspace --exclude cablepath-desktop-tauri` | VERIFIED, all pass |
| project-store sources tests | VERIFIED, 10 pass (incl. v3 to v4 migration with backup) |
| clippy `-D warnings` (workspace, UI demo, UI tauri wasm32), fmt | VERIFIED, clean |
| `cargo check -p cablepath-desktop-tauri`, Windows run | NOT RUN (needs the PC) |

## Known issues
- On Windows, read-only copies make test temp folders harder to delete; the test
  `Drop` ignores that, so a few temp folders may remain on the PC after a test run.
- Hash then copy reads a linked file once and a copied file twice (copy pass + check).
  A file changed between the first hash and the copy is refused, not stored.
- Not built: Tauri commands, the "Fichier source" panel (left pane), import runs that
  reference a source (M2.1 and M2.3).

## Next step
Add Tauri commands `register_source` and `list_sources`, and replace the left-pane
not-built panel with a source list (name, policy, SHA-256 short, verify status).
