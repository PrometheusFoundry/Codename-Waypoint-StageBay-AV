# Handoff: project validation engine, first increment (revamp stage 12a, spec §12)

- Owner: GIDEON (cloud session)
- Date: 2026-12-01
- Status: VERIFIED in the cloud (tests, clippy, wasm32, real Tauri window on Linux, synthetic data). Windows NOT RUN.
- Objective: spec §12 "Validation engine": checks from actual project data, each issue with severity, description, affected object, suggested correction and a link; resolve from the panel; errors, warnings and info kept apart.

## Verified accomplishments
- **Core** (`crates/app-core/src/validation.rs`, new, pure): `validate(&WorkspaceStateDto)` runs on every saved state (`WorkspaceStateDto.validation`, `#[serde(default)]`). It reads the cable list with the core's own findings, the reconciliation, the sheet lines and edits, the drawing scale and the opening notices. No new length logic.
  - Drawing: none imported (Info, `DRAWING_MISSING`); scale unknown (Error, `DRAWING_UNCALIBRATED`); scale only from the file header (Info, `SCALE_FROM_HEADER`).
  - Traced cables: no type (Warning, `CABLE_TYPE_MISSING`); De/À without an equipment TAG (Warning, `ROUTE_ENDPOINT_MISSING`); measurement findings (Error, `MEASUREMENT_INVALID`); no standard length long enough (Error, `LENGTH_INSUFFICIENT`); type without usable lengths (Error, `STANDARD_LENGTHS_MISSING`, not repeated when the type is missing); unapproved slack rule (Warning, `RULE_NOT_APPROVED`, once per rule); joined reels (Info, `STOCK_JOINED`); any other core Error (`CALCULATION`).
  - Saved route not retraced (Error, `ROUTE_NOT_RESTORED`).
  - Pull sheet (from the reconciliation): line without a route (Warning, fix = trace); route without a sheet line (Info, missing source reference); missing endpoint, unreadable quantity, duplicate, type/quantity mismatch (Warning). `UNRESOLVED_ASSIGNMENT` is skipped when the route already has `CABLE_TYPE_MISSING`/`STANDARD_LENGTHS_MISSING`.
  - Manual edit whose sheet value changed since (Warning, `SHEET_EDIT_STALE`: "invalid manual overrides").
  - Opening notices: a file that could not be loaded (Error, `PROJECT_FILE`), other notices (Warning).
  - Sorted errors, warnings, info; stable `id` per code and object; one issue per code and object.
- **UI:**
  - New "Validation" section (sidebar). Summary counts, severity filter, one card per issue (icon and colour per severity, object, code, message, "Correction : …", fix button).
  - Fix buttons: "Ouvrir sur le plan" (selects and frames the route), "Tracer" (starts tracing the sheet line), "Ouvrir dans Takeoff" (Takeoff page searched on that line), "Ouvrir Réglages", "Aller au plan".
  - Top bar chip "Validation OK / · N err. · N avert." (green/amber/red), tooltip with full counts, opens the panel. Only with an open project.

## Decisions
- Validation reads the state DTO, so it can never disagree with what the screens show, and it never adds lengths.
- The scale read from a DXF header is Info, not a warning: the header is a valid source (ADR-0004); confirming or calibrating removes it.
- No export blocking yet: spec §12 says not to block on noncritical warnings unless configured; export gating on Errors is 12b.

## Files changed
- crates/app-dto/src/lib.rs (`ValidationIssueDto`, `WorkspaceStateDto.validation`)
- crates/app-core/src/{validation.rs (new), lib.rs, workspace.rs}, crates/app-core/tests/{validation.rs (new), measurement_flow.rs}
- apps/desktop-ui/src/{validation_ui.rs (new), lib.rs, app.rs, project_ui.rs, shell.rs, workspace_state.rs}, style.css, tests/validation_ui.rs (new)

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: VERIFIED, 501 passed, 0 failed. New:
  - core (2 + assertions): empty project = DRAWING_MISSING only; issues complete and sorted; header scale Info; type missing per cable without duplicates; sheet line → trace fix; types assigned → no type issues, no errors; stale manual edit after a sheet update; uncalibrated drawing = DRAWING_UNCALIBRATED + MEASUREMENT_INVALID errors, cleared by confirming the unit;
  - UI (2): counts, chip text and tone, filter, fix labels; panel cards with object/correction/fix, clean and no-project states.
- clippy `-D warnings` (workspace all targets; wasm32 `--features tauri`) and fmt: VERIFIED clean.
- Real Tauri window (release build), synthetic venue DXF, 3 traced cables, synthetic inventory, `pull9.csv`:
  - empty project: chip "Validation OK", panel shows DRAWING_MISSING (Info);
  - after setup: "Validation · 7 avert." (3 types missing, 3 sheet lines without route, MON-09 missing destination) and 4 info;
  - "Ouvrir sur le plan" on C-001: Plans with route details; XLR3 assigned to all three from the Takeoff bulk bar: chip "Validation · 4 avert.", STOCK_JOINED info appears;
  - "Tracer" on SPK-L-01: Plans with the Route tool on; "Ouvrir dans Takeoff" on MON-09: Takeoff searched on MON-09, one row; Erreurs filter empty. No alerts.
  - Screenshots: project files `cablepath/e2e-2026-12-01-validation/`.
- Windows: NOT RUN.

## Known issues
- At 1600 px the top bar now hides the drawing name (it stays in the sidebar overview); the bar needs a compact layout.
- No dispositions yet (implementation plan §7: warnings need a reviewer and reason; overrides with author/timestamp). No "resolved/accepted" state per issue.
- No export gating, no validation sheet in exports, no takeoff "Statut de validation" column or bulk validation (spec §10).
- "Unresolved import warnings": only what is saved (unreadable quantity, missing endpoint, duplicates); a staged preview's issues are shown in the review, not here.

## Next step
Stage 12b: validation status per cable in the takeoff (column and filter, bulk "valider la sélection"), export summary with errors blocking an approved export, and dispositions (reviewer + reason) for warnings.
