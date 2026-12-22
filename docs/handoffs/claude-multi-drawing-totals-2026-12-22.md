# Handoff: every drawing's cables in totals and exports

- Owner: Claude (thread "Redesign StageBay UI with Opus 5.6"); no other agent invoked.
- Date: 2026-12-22. Follows `claude-drawing-tabs-2026-12-22.md`, which listed this gap.
- Scope: a cable traced on a drawing that is not open had no length in the cable list, totals and exports. ADR-0011 rules kept: one cable on one drawing, scale per drawing, lengths from the engine only.

## What changed
- `crates/app-core/src/workspace.rs`: `closed` holds the traced routes of closed drawings (memory only). `measured_lines` gives the lines and engine results of every drawing, in drawing order, and feeds the cable list, exports, pull list, groups, reconciliation and validation. `measure_closed` reads the closed drawings on open; `measure_all` / `measure_drawings` include large files.
- Library, slack, inventory and type renames reach closed drawings. Type and note can be set on their cables. Editing a shared run of a closed drawing is now refused (it would have left lengths measured on the old points).
- `crates/app-dto`: `RouteSummary.drawing`, `UnrestoredRouteDto.unmeasured` (both optional when read).
- `crates/export`: a last `Plan` column in CSV, XLSX and PDF, only for a project with several drawings. One-drawing files are unchanged.
- Tauri: `ws_measure_drawings`; the four cable exports measure every drawing first; `ws_open` and these exports run off the main thread.
- UI: lengths and drawing name for every cable, "Ouvrir le plan" in the details of a cable on a closed drawing, "Mesurer ces câbles" when a large drawing was not read. The cable type menu no longer shrinks beside its warning.

## Checks
- VERIFIED: whole workspace test suite, 1,277 passed, 0 failed (before a last CSS edit; the desktop-ui tests were run again after it); clippy `-D warnings` and fmt clean.
- New tests in `crates/app-core/tests/multi_drawing.rs`: same result open or closed, total equals the sum, export does not depend on the open drawing, inches and millimetres in one project, library/slack/type/note on a closed drawing, changed file, large file, shared runs.
- VERIFIED in the real window on Linux with two SYNTHETIC drawings (DWG and DXF): both lengths, project total, reopening, type set on a closed drawing, CSV and PDF, opening the cable's drawing, 1200 px width.
- NOT RUN: Windows, macOS, real client drawings, the large-file button in the real window, time and memory with several real DWG files.

## Known limits
- Opening a project now reads every closed drawing under 30 MB that owns cables, so it takes longer with many drawings.
- The annotated DXF still covers the open drawing only.
- ADR-0011 is still PROPOSED, AWAITING USER APPROVAL.

## Skills used
superpowers:verification-before-completion.

## Next step
Open a project with two real DWG files on Windows, trace on both, and compare one length of each with a known dimension.
