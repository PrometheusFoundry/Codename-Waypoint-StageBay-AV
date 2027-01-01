# Handoff: cable ID rule (slice 3 of cable IDs, routes and exports)

Owner: Claude (cloud session). Date: 2027-01-01.

## Scope
Project pattern (`{DEPT}-{TYPE}-{nnn}`, e.g. `AUD-XLR-001`), migration 52 (rule + one
high-water counter per prefix). `trace_with_rule(picks, department, cable_type)`;
commands `ws_trace_typed`, `ws_cable_id_pattern`, `ws_set_cable_id_pattern`.
Department code = first 3 letters of its key (audio = AUD); type code = up to 6 letters/digits.
Default pattern is empty: ids stay `C-nnn`. Without a department or type the pattern cannot
apply and the cable gets `C-nnn` (nothing refused). Issued ids are never rewritten; numbers are never reused.

## Checks
- app-core and project-store test suites: PASSED (VERIFIED, cloud). Tauri build, clippy, Windows run: NOT RUN.
- Not built: UI for the pattern and for picking a type at trace time (navigation thread owns screens).
- Custom department codes (e.g. a 2-letter code) are not supported yet.

## Next
Five-length columns (XLSX details sheet + JSON), then label templates, SVG, PNG.

## Storage & Cleanup Report
NOT RUN (cloud session, no measurement). Nothing removed; target/ kept.
