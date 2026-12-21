# Handoff: show file phase 7, consolidated reports

- Owner: GIDEON (this session only; FORGE, ORACLE and CRITIC were not invoked)
- Date: 2026-12-21
- Scope: ADR-0010 phase 7. No migration (read-only over existing rows).

## Files
- `crates/showfile/src/report.rs`: `Report`/`Table`/`Lang`, `to_csv` (BOM, CRLF, formula guard), `payload_summary`.
- `crates/project-store/src/reports.rs`: `master_report`, `department_report`.
- `crates/export/src/report.rs`: `report_xlsx` (info sheet + one sheet per table, strings only), `report_pdf` (paginated, header per page).
- Tests: `showfile/tests/report.rs` (3), `project-store/tests/reports.rs` (6), `export/tests/report.rs` (3).

## Master report tables
Show, departments and readiness (records, open notices), records, dependencies (with broken-reference state), dependency rules, shared resources, change log (one row per notification, with who closed it), open sync conflicts, layers to recheck.
A department report has: its records, dependencies touching it, its change-log rows, its conflicts.

## Decisions
- Reports are read-only views built through existing store methods, so they cannot disagree with the data.
- Cells are text only; an empty cell stays empty. Nothing is estimated.
- French is the default language; English is selected with `Lang::En`.

## Checks
- VERIFIED: cargo tests for showfile, project-store, app-core, export pass; clippy 0 warnings.
- NOT RUN: Tauri commands and UI for reports, opening the XLSX in Excel, viewing the PDF in a reader (structure is checked, not rendering), Windows, macOS.

## Known gaps
- Equipment-specific columns (quantities, weights, power) depend on the payload schemas departments choose; reports show `key=value` details for now.
- Crew, schedule and task reports need those record kinds to exist; they will appear in the records table by kind.
- Permissions are not built yet.
- Migrations: 22 is ADR-0011 stage A (PR 152), 23 shared drawings, 24 changes. This branch is stacked on both.

## Next step
Permission layer (roles and scoped grants), then app-layer commands and UI for phases 3 to 7.
