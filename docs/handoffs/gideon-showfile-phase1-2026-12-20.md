# Handoff: show file phase 1 (core)

- Owner: GIDEON (Claude session). Date: 2026-12-20. Status: PARTIALLY VERIFIED (tests run in the cloud; no UI, Windows or macOS run).
- Scope: ADR-0010 phase 1. Master Show File info, departments (minimal), records with owner, revision, tombstones and an append-only history.
- Stacked on `claude/showctl-store-1766300100` (PR 137), which holds migration 16; this PR adds migration 18. Retarget to `main` once 137 merges.
- Files: new `crates/showfile` (pure rules: id/kind/reference checks, revision rule, status codes), `crates/project-store/src/showfile.rs` + `tests/showfile.rs`, migration 18 (main now holds 16 LED wall and 17 show control) and `StoreError::ShowFile` in `project-store/src/lib.rs`, French error text in `app-core/src/lib.rs`, workspace `Cargo.toml`/`Cargo.lock`.
- Decisions: show info is the reserved record `show` (kind `show.info`) so it shares the revision history; `show.*` kinds are reserved; payload is an opaque JSON object checked by SQLite (no new dependency); timestamps come from SQLite, never the pure crate; conflicts compare revisions only; a write over a tombstone with the right base restores the record; departments cannot be deleted (archiving arrives in phase 2).
- Checks: `cargo test -p cablepath-showfile -p cablepath-project-store -p cablepath-app-core` all pass (new: 4 pure tests, 8 store tests incl. stale write, bad input, tombstone/restore, DB triggers refusing UPDATE/DELETE of history, old-project migration keeps the run of show); `cargo clippy --all-targets` 0 warnings on those crates; `cargo fmt` clean. NOT RUN: UI crate build, Tauri build, Windows, macOS.
- Known gaps: no department edit/archive/templates yet (phase 2); no permissions or UI; module indexing via `source_ref` is stored but no adapter writes it yet.
- Next: phase 2, configurable departments (create, edit with history, archive, optional template seeds, per-department list), tests first.
