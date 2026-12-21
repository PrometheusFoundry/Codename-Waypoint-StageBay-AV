# Handoff: show file phase 4 (dependencies)

- Owner: GIDEON (Claude session). Date: 2026-12-20. Status: PARTIALLY VERIFIED (cloud tests; no UI, Windows or macOS).
- Stacked on `claude/showfile-sync` (PR 147). Retarget to `main` once 147 merges.
- Scope: ADR-0010 phase 4. Record references (`sf_ref`), user-created dependency rules with history (`sf_dependency_rule`), 14 starter rules from the brief's pairs (audio-video, video-lighting, audio-staging, staging-power, power-all) as editable seed rows, shared-resource view, unresolved-reference tracking, and `impact_of(record, revision)`.
- Files: `crates/showfile/src/deps.rs` (rule matching, `changed_fields`, templates), `crates/project-store/src/deps.rs`, migration 21, tests `showfile/tests/deps.rs` (3) and `project-store/tests/deps.rs` (7). Old-project migration tests now rewind by dropping every `sf_` table.
- Rules: a rule says "a change to kind K (optionally field F) of department A may affect department B". Creation, deletion and restore count as changing every field. Impact = rules that fire + records that reference the changed one; the owner is never listed as affected by its own change. Impact only flags possible effect; nothing says a department has or has not accounted for it (that is phase 6: notify, acknowledge, track).
- Checks: `cargo test -p cablepath-showfile -p cablepath-project-store -p cablepath-app-core` pass; clippy 0 warnings; fmt clean. The LED wall example is a test: a wall change flags audio, lighting, power and staging.
- Not done (stated, not claimed): resource quantity conflicts and availability (needs quantities and time ranges on resources), schedule conflicts, a screen for any of this, app commands for rules and references.
- Next: phase 5 (shared drawings: master plan, department layers, overlays, drawing revisions) or phase 6 (change records, notifications, acknowledgements) on top of `impact_of`; phase 5 first per the agreed order.
