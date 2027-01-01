# Handoff: production package (S2)

Owner: Claude (thread worker). Date: 2027-01-01. Status: PARTIALLY VERIFIED.

## Scope
`ProjectWorkspace::produce_package(generated_at)` runs the existing exporters (pull list, cue sheet, gear patch, racks, IP list, gear list, patch diagrams PDF, documentation), copies the results into `exports/package-<stamp>/` and writes `MANIFEST.txt` (size and SHA-256 per file, skipped documents with their reason).

## Files changed
- `crates/app-core/src/package.rs` (new), `lib.rs` (module), `Cargo.toml` + `Cargo.lock` (`sha2`, MIT/Apache-2.0, pure Rust, offline; already used by project-store)
- `crates/app-core/tests/documentation.rs` (one test)

## Decisions
- A document with nothing to export is listed as skipped with its own message. Nothing is filled in.
- Package letters A, B, C... go up with every package. Files carry their generation date, so "unchanged data" cannot be read from the bytes. The per-document letters from S1 are the data-based ones.
- Originals in `exports/` stay. The package folder is never overwritten.

## Checks
- app-core `documentation` test file: 4 passed (new test covers empty project refused, included/skipped lists, manifest hashes, second package = B in a new folder).
- NOT RUN: full workspace tests, clippy, Tauri command, UI button, LED exports, cable-needs and label exports (not in the package yet), real window.

## Remaining
Tauri command + button, more documents in the package (LED, labels, cable needs, takeoff CSV/XLSX), stamp on each.

## Next step
S3 activity timeline.

## Storage & Cleanup Report
Measurements NOT RUN (cloud session, no measurement). Build artifacts removed: none. Remaining oversized directories: UNVERIFIED. Skipped: all cleanup (policy forbids wholesale `target` deletion). Recommended: measure `target` on the next local session.
