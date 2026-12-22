# Handoff: GDTF reader, slice 1

Owner: audit thread (cloud, Sonnet 5.5). Date: 2026-12-22. Status: PARTIALLY VERIFIED.

- **Scope:** `crates/gdtf` (new), ADR-0013, notice `docs/third-party/pygdtf-NOTICE.md`, workspace member added. No migration, no UI, no other crate touched.
- **Checks:** `cargo test -p cablepath-gdtf` 8 passed; `cargo clippy -p cablepath-gdtf --all-targets` no warnings; `cargo fmt --check` clean (Linux cloud, 2026-12-22). Not run: whole-workspace build, Windows, macOS, any real `.gdtf`.
- **Decisions:** see ADR-0013. Power consumption deliberately untyped (spec element unconfirmed).
- **Known gaps:** geometry tree, channel functions and wheels not read; GDTF 1.0 and 1.1 untested; no real manufacturer file.
- **Next step:** Mubeen supplies one or two real `.gdtf` files (user-supplied, outside git unless sanitised), then `crates/mvr` with the same limits, then the equipment-table migration and staged diff. Check main for the next free migration number first.
