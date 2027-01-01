# Handoff: open-source studies (docs only)

Owner: GIDEON session (no subagents). Date: 2027-01-01. Status: PROPOSED.

Scope: five study notes under `docs/research/open-source-studies/` (Ontime, Companion, OLA, QLC+, OpenTimelineIO). Ideas only, no code copied.
Files changed: the six files in that folder, this handoff.
Decisions: licence verdicts are "ideas only" for all five (see folder README).
Checks: licence files read on GitHub (VERIFIED); READMEs read except OLA (NOT READABLE from the cloud box). Nothing built or run; no tests apply (docs only). Doc sites unreachable: statements marked [NYV].
Known issues: OLA note rests on general knowledge. Companion module licences not checked.
Remaining: check [NYV] items against real docs (PC clone or allowed hosts). Cue record fields and the optional Gideon layer are in the plan file, not built.
Next step: review the notes, then decide if the [NYV] check is worth doing.
Skills used: none invoked.

## Storage & Cleanup Report
Disk space before/after: NOT RUN (cloud session, docs only, no build). Storage recovered: none. Build artifacts removed: none. Remaining oversized directories: UNVERIFIED (not measured). Cleanup skipped: none needed. Recommended: none.

## Addendum: cue fields slice 1 (same branch)
Added `crates/showctl/src/cue_meta.rs` (`CueMeta`: department, description, notes, related media, related equipment, depends_on; `unresolved()` reports dangling refs and self-dependency) and `Cue.meta` (default empty). Plan: /mnt/project-files/plans/cue-fields-studies-gideon-plan-2027-01-01.md.
Checks: `cargo test -p cablepath-showctl` 144 passed (6 new), `cargo check -p cablepath-app-dto -p cablepath-export` OK. NOT RUN: full workspace tests, clippy, wasm build.
Not done: persistence (next free migration, activity log), Details inspector tab, preflight use of `unresolved()`. Fields are not saved yet: `app-dto` sets `meta` to default.
