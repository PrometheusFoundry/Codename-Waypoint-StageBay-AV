# Handoff: Run of show storage — 2026-12-19
Migration 15 (append only): `show_cues(position, name, duration_ms)`; the table refuses a blank name and a negative length. `ProjectStore::save_show` replaces the whole list in one transaction; `load_show` returns it in running order (`ShowRecord`, plain tuples). Test `tests/show.rs`: round trip across reopen, order kept, a bad save rolls back whole. All 61 project-store tests pass; clippy clean.
NOT DONE: app-core command, UI, countdown page. Next: `set_show`/state field in app-core, then a "Conduite" page using `cablepath-timing`.
