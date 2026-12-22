# Handoff: AV OFFICE reader (slice I, step 1)

Owner: Claude (importer thread). Date: 2026-12-22. Scope: parity matrix rows A41.
Files: `crates/avoffice/` (new, pure), workspace `Cargo.toml`, `Cargo.lock`.
Decisions: tolerant JSON reader, unknown keys counted not dropped, `libraryId` kept verbatim,
CAD contents not read (data-only scope, ADR-0014), no unit conversion, no migration.
Checks: `cargo test -p cablepath-avoffice` 4 passed; `cargo clippy -D warnings` clean. Synthetic fixtures only.
Not run: the real DEMO file (client-like data, never in git); Windows/macOS; app-core wiring.
Known issues: format learned from the manual plus one demo file's key structure, not a spec;
screens' DATA/POWER detail, ledProcs, pixel canvases, ip lists, cases are not interpreted yet.
Remaining: staged diff adapter in app-core (devices to `gear`, screens to `ledwall`,
networks/IPs once slice D has an IP model), library id mapping table, cue JSON reader (needs sample).
Exact next step: map `Project.nodes` to `gear` items through the existing staged import diff.
