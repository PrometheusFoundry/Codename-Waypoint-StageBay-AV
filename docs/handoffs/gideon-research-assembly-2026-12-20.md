# Handoff: research assembly (GIDEON, 2026-12-20)

Owner: GIDEON (research thread, assembly role). Scope: docs and one developer script. No application code changed.

## Files added or changed
`docs/research/feature-matrix.xlsx` (21 sheets: Read me, Summary, Master with 472 rows, 17 per-app sheets, Licensing), `docs/research/licensing-questions.csv`, `docs/research/architecture-analysis.md`, `docs/research/integration-strategy.md`, `docs/research/development-roadmap.md`, `docs/research/README.md` (updated), `scripts/build-research-workbook.py`, `.gitignore` (one exception for the research workbook).

## Decisions
- The workbook is generated from the CSVs, so no two PRs edit it by hand. Integration Method is normalised to a Class column (A native, B external, C repository, studied only); the original text stays in the CSVs.
- Summary counts are build-time values, not formulas.
- The architecture builds on the existing crates (reuse first): one project store, one equipment and port model grown from `signalflow`, one asset register, one cue list, one `integration` boundary crate.

## Checks and outcomes
- All 17 CSVs have the same 11-column header and consistent row widths: PASSED (script).
- Workbook rebuilt and reloaded with openpyxl; sheet list and summary totals read back: PASSED.
- Unclassified Integration Method values: none (script exits non-zero otherwise).
- No application build or tests run (NOT RUN, not applicable). Test counts quoted are annotation counts.
- Hands-on product testing: NOT RUN for every product.

## Known issues
- Two files are numbered ADR-0009 (LED wall module and Flashback/Media Server); owners should renumber one.
- The Flashback parity matrix was not found on main; its owner thread should add or link it.
- `showctl` exists only on branches; the architecture treats it as unshipped.

## Agents and skills
Agents invoked: none (GIDEON only). Skills used: none invoked; `verify` not run (docs only).

## Exact next step
Mubeen reviews the draft PR, answers the decisions in `architecture-analysis.md` section 8, and says which product to connect first.
