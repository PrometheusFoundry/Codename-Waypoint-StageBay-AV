# Handoff: reference software audits, PR 1 (GIDEON, 2026-12-20)

Owner: GIDEON (research thread, assembly role). Scope: docs only. No code changed.

## Files added
`docs/research/README.md` (conventions), `software-audits/{davinci-resolve,gearconnect,autocad,vectorworks,waypoint}.md`, `feature-matrix/{davinci-resolve,gearconnect,autocad,vectorworks,waypoint}.csv` (section 26.5 columns, 94 feature rows in total).

## Decisions
- Layout under `docs/research/` follows Mubeen's listing (software-audits, feature-matrix); per-app CSVs so the later xlsx build never conflicts.
- Evidence labels follow section 26.4. No row is labelled Hands-on tested.
- GearConnect: public pages only (home, pricing). No file format inspected.

## Checks and outcomes
- CSV structure: every row has 11 columns (checked with a script): PASSED.
- Facts: read from the DaVinci Resolve 21 manual PDF, Autodesk DXF reference and glossary, Vectorworks product pages, MVR/GDTF spec text, GearConnect home and pricing pages, and the repository itself.
- No code built or tests run (NOT RUN, not applicable). Test counts in the Waypoint audit are counts of annotations.

## Known issues
- Resolve, AutoCAD, Vectorworks audits are documentation level only; interface behaviour needs hands-on sessions on the PC.
- A guessed docs host for GearConnect was refused by the network and not pursued.
- QLab, Resolume, Mixing Station draft tables were handed to the other research threads (copies in project files, not in git).

## Agents and skills
Agents invoked: none (GIDEON only). Skills used: none invoked; `verify` not run (docs only).

## Remaining work
Assembly: `feature-matrix.xlsx`, `architecture-analysis.md`, `integration-strategy.md`, `development-roadmap.md`, after groups B and C land. Links to the ledwalltool and Flashback parity matrices.

## Exact next step
Review PR 1; then merge the other groups' audits and build the workbook from the CSVs.
