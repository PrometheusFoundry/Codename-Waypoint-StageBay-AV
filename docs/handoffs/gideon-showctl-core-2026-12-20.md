# Handoff: showctl core (ADR-0009 slice 1), 2026-12-20
Owner: GIDEON (thread "Plan Flashback and Media Server in StageBay", run on Sonnet 5.5; no sub-agents invoked, no CRITIC review yet).
Scope: new pure crate `crates/showctl`: channel syntax, fixture patch (validate, resolve, owner), universe state with integer-ms fades and keepalive, Art-Net and sACN packet builders, cue list and GO engine (pre-wait, auto-continue, auto-follow, disarm, panic, reset, standby). Ported from Flashback Player's lighting logic (own code); cue engine is new.
Files: `crates/showctl/**`, `Cargo.toml`, `Cargo.lock`, `docs/decisions/ADR-0009-...` (PR 116, base of this PR).
Checks: `cargo test -p cablepath-showctl` 26 passed, 0 failed; `cargo clippy -p cablepath-showctl --all-targets -D warnings` clean; fmt applied. VERIFIED (Linux cloud).
NOT RUN: workspace-wide tests, wasm build, Windows, macOS, real lamps (packet layouts UNVERIFIED), any UI. Nothing is wired to the app yet.
Known gaps: no media cue types, no persistence, no groups/goto/load cues, messages French only (no English mapping yet).
Next: slice 2, migration for cue list and patch plus Show Control workspace UI (cue list, standby, GO, patch editor, dashboard) and Live Mode reading the same list.
