# Handoff: document stamp and stale flag (S1)

Owner: Claude (thread worker). Date: 2027-01-01. Status: PARTIALLY VERIFIED.

## Scope
First slice of "documents, revisions, multi-operator" (ideas phase 4). Documentation PDF (racks, IP list, gear list) gets a real revision letter and a stale check.

## Files changed
- `crates/showfile/src/docstamp.rs` (pure: revision letters, next revision, state)
- `crates/project-store/src/docstamps.rs`, migration 49 (`doc_stamp`, append-only), exports in `lib.rs`
- `crates/app-core/src/documentation.rs` (`documentation_state`, `export_documentation` now `&mut self`, revision from stamp instead of fixed "A")
- tests: `project-store/tests/docstamps.rs`, `app-core/tests/documentation.rs`

## Decisions
- Revision moves only when the source text (language and date independent) changes. Same data printed twice keeps the same revision.
- Hash is SHA-256 of the source text; no new dependency.
- Units and unresolved count are stored but the documentation set passes empty units and 0 unresolved; nothing is guessed.

## Checks
- showfile lib tests (3), project-store docstamps (2), store (28), persistence_edge_cases (18), app-core documentation (3): passed.
- NOT RUN: full workspace tests, clippy, Tauri/UI build, any real window. No screen shows the stale flag yet.

## Known issues / remaining
- Other exports (cable schedule, pull list, LED, patch lists, cue sheet) do not use stamps yet.
- No UI for stale state. No "units" line printed in the PDF header.

## Next step
S2: production package that bundles stamped documents with a manifest.

## Storage & Cleanup Report
Disk space before/after, recovered: NOT RUN (cloud session, no measurement taken). Build artifacts removed: none. Remaining oversized directories: UNVERIFIED (`target` not measured). Cleanup skipped: all (policy forbids deleting `target` wholesale). Recommended: measure `target` on the next local session.
