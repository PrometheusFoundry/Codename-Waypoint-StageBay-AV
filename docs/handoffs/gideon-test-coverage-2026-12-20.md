# Handoff: test coverage gaps (GIDEON, 2026-12-20)

Owner: GIDEON session (Sonnet 5.5 served this session; the repo pins Opus 5.5, so the pin was NOT met). Scope: add focused deterministic tests for the engine and app core, test-first where a bug showed up.

## Result
- Baseline (workspace minus tauri/desktop-ui): 386 passed, 0 failed.
- After: 758 passed, 0 failed, 2 ignored (suspected-bug tests awaiting a decision). VERIFIED by `cargo test --workspace --exclude cablepath-desktop-tauri --exclude cablepath-desktop-ui`.

## Bugs found and fixed (each with a test that failed first)
1. Cable-type names matched with ASCII-only case folding in the form but Unicode folding in file import: « Câble Équilibré » and « câble équilibré » became two types by hand but were refused in a file. Now one rule, `library::names_match`, used by library, plan rename, workspace rename and reconcile.
2. `timing::format_hms` printed `-1:-1:-1` for negative times. Now wraps (rem_euclid).
3. Inventory product names such as `25'6"` were stocked as exactly 25 ft (silently dropping 6 in). Now no length, for every inch spelling covered (`"`, `''`, curly, `1/2`, `.5`, hyphen, spaces).
4. project-store counters (next route/run/type number) could go down on save, allowing id reuse. Now `MAX(old, new)` in SQL.

## Suspected bugs NOT fixed (ignored tests, need a decision)
- `originals_archive_edge_cases.rs`: create_archive does not check stored originals against their registered SHA-256, so a corrupted original is archived with a consistent manifest.
- `persistence_edge_cases.rs`: a sheet reading with a single empty header cell `[""]` reloads as no headers.

## Observations (pinned, not changed)
- Slack policy keys are case-exact; routes carry canonical library names so this holds today.
- Reconcile has no length mismatch code or tolerance; sheet lengths stay raw text.
- DXF `$INSUNITS` 7 (km) maps to Unknown (fails safe).
- Inventory matching does not fold accents (documented ASCII table).
- Unit-test names in label presets remain UNVERIFIED against a printed sheet.

## Agents actually invoked
FORGE x4 (inventory, pullsheet+reconcile, project-store, domain+cad), CRITIC x1 (static review of the src changes; no shell, so PARTIALLY VERIFIED; its inch-spelling findings were applied). ORACLE and the other named agents were not invoked. Their handoffs: `forge-*-2026-12-20.md`.

## Not run
Tauri/desktop-ui crates, Windows/macOS, clippy on all crates, DWG conversion, annotate_dxf, xlsx/ods edge cases, PDF table reconstruction.

## Next step
Review the draft PR; decide on the two ignored tests.
