# Handoff: AV OFFICE to Gear staged preview (slice I, step 2)

Owner: Claude (importer thread). Date: 2026-12-23. Matrix row A41.
Files: `crates/app-core/src/avoffice_import.rs`, `crates/app-core/tests/avoffice_import.rs`,
`crates/app-core/Cargo.toml`, `lib.rs`, matrix migration-note correction. No migration.
Decisions: items keyed `avo-<node id>` (repeatable); port direction only from drawn cables
(source out, target in); signal and connector left empty because AV OFFICE files do not carry
them; untouched ports not invented; library id kept in notes; duplicate cable into a fed input
is rejected with the Gear rule's reason.
Checks: `cargo test -p cablepath-app-core --test avoffice_import` 2 passed; clippy -D warnings clean.
Not run: full app-core suite, real demo file, UI, Windows/macOS.
Known issues: no UI or command yet; patches carry no cable id; LED screens, networks, racks not staged yet.
Exact next step: expose preview/apply as an app command with a diff view on the Gear page.
