# Handoff: warning dispositions and validation in exports (revamp stage 12c, spec §12/§14, plan §7)

- Owner: GIDEON (cloud session)
- Date: 2026-12-01
- Status: VERIFIED in the cloud (tests, clippy, wasm32, real Tauri window on Linux, synthetic data). Windows NOT RUN.
- Objective:
  - Implementation plan §7: a warning needs a disposition (reviewer and reason), and every override records its author and timestamp.
  - Spec §14: exports carry a validation status column and a validation report.

## Verified accomplishments
- **Store (migration 13):**
  - `validation_dispositions` holds one current acceptance per issue id: code, message as accepted, reviewer, reason, `accepted_at` (UTC, set by SQLite). Blank reviewer or reason is refused by the table.
  - `validation_disposition_history` is append-only (triggers refuse UPDATE/DELETE). Each accept or withdraw adds a row in the same transaction. A withdrawal records who withdrew it and the reason that was withdrawn.
  - Methods: `accept_issue`, `withdraw_issue`, `load_dispositions`, `disposition_history`.
- **Core:**
  - `accept_validation_issue(id, reviewer, reason)` checks the inputs: reviewer and reason are trimmed and required, and the issue must be shown now. Only warnings can be accepted: an error is refused ("une erreur ne s'accepte pas"), and so is an info.
  - `withdraw_validation_acceptance(id, reviewer)`.
  - `state()` marks accepted warnings (`ValidationIssueDto.disposition`) through the pure `validation::apply_dispositions`. An acceptance holds only while the warning's id **and message** are unchanged.
  - `WorkspaceStateDto.validation_history` carries the history.
- **Tauri:** `ws_accept_issue(issueId, reviewer, reason)`, `ws_withdraw_issue(issueId, reviewer)`.
- **UI:**
  - Validation panel: each warning has "Accepter…", which opens Réviseur + Raison fields. The confirm button stays disabled until both are filled. The reviewer name is kept for the next acceptance.
  - An accepted warning shows a green card with "Accepté par X le date : raison" and "Retirer l'acceptation", which asks for the reviewer.
  - "Historique des acceptations (N)" lists the history, newest first.
  - Summary: "N avertissement(s) dont M accepté(s)". Accepted warnings no longer count in the top bar chip.
  - Takeoff: badges count open issues only. A cable whose only issues are accepted warnings gets a green "accepted" badge. Acceptances appear in the tooltip and in "Valider la sélection".
  - Export: "Validation avant export : … dont M accepté(s)".
- **Exports** (`ExportMeta.validation`, filled by the core):
  - CSV/XLSX cable list: new last columns "Validation" (Erreur / Avertissement / Info / Accepté / OK, the worst open severity) and "Problèmes de validation" (`CODE: message [accepté par X : raison]`).
  - XLSX: new "Validation" sheet with Sévérité, Code, Objet, Message, Correction and Disposition ("À corriger", "Ouvert", "Accepté par … le … : …"). The engine findings sheet is renamed "Constats du moteur". The Info sheet gets a validation summary line.
  - PDF: "Validation" column in the cable table, plus a "Rapport de validation" section (summary and one row per issue).
  - The bytes are still deterministic, and the clock is still not read.

## Decisions
- Acceptances are written straight to the store (one transaction each), not through `save_workspace`. That way the history can name the reviewer who withdrew, and the time comes from the store, so the core stays clock-free.
- An acceptance is tied to the exact message. If the situation changes (for example, a different count), the warning reopens, and the old acceptance stays in the history.
- An acceptance whose warning has disappeared is kept, not deleted. If the identical warning returns, it is accepted again. The test covers this.
- The selection export uses the whole project's validation for its report. Its per-cable column only shows the exported cables.
- Errors still need the 12b go-ahead to export. Without approved/frozen revisions, they don't hard-block.

## Files changed
- crates/app-dto/src/lib.rs (`ValidationDispositionDto`, `ValidationHistoryDto`, `ValidationIssueDto.disposition/accepted()/concerns()`, `WorkspaceStateDto.validation_history`)
- crates/project-store/src/{lib.rs (migration 13), validation.rs (new)}, tests/validation.rs (new)
- crates/app-core/src/{validation.rs, workspace.rs}, tests/validation_dispositions.rs (new)
- crates/export/src/{lib,csv,xlsx,pdf}.rs, tests/export.rs
- apps/desktop-tauri/src-tauri/src/lib.rs
- apps/desktop-ui/src/{validation_ui,app,api,project_ui,shell,takeoff}.rs, style.css, tests/validation_review.rs (new), tests/validation_{ui,takeoff}.rs (constructor field)

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: VERIFIED, 516 passed, 0 failed. New:
  - store (1): replace, withdraw, blank refusals, history order after reopen, append-only triggers.
  - core (5):
    - accept with trim, saved across reopen, withdraw with reviewer, history rows;
    - unknown/info/error refused, nothing written;
    - corrected warning leaves the list, but the history stays;
    - acceptance tied to the message;
    - CSV/PDF export from the workspace.
  - export (3 + 2 updated): CSV status and issue columns; XLSX Validation sheet, dispositions, summary, determinism; PDF report.
  - UI (3): counts/chip; panel form, disabled confirm, accepted card, history, withdraw form, read-only panel; takeoff accepted badge and export summary.
- clippy `-D warnings` (workspace all targets; wasm32 `--features tauri`) and fmt: VERIFIED clean.
- Real Tauri window (release build): synthetic venue DXF, 3 traced cables, synthetic inventory, `pull9.csv`.
  - Chip "Validation · 7 avert."; 7 "Accepter…" buttons.
  - On C-001 CABLE_TYPE_MISSING, confirm stays disabled until reviewer and reason are typed. Accepted: "Accepté par Revue A le 2026-12-01 04:24:46 : Type XLR3 confirmé sur place". Chip "6 avert.", one history row, no alerts.
  - Takeoff badge on C-001 went from warning to info: its remaining open issue is ROUTE_NO_SHEET_REF.
  - Rapports: "0 erreur(s) · 7 avertissement(s) dont 1 accepté(s)", CSV enabled.
  - Exported files:
    - CSV/XLSX/PDF written. CSV C-001 is "Info" with the acceptance in "Problèmes de validation"; C-002 is "Avertissement".
    - XLSX sheets: Liste de câbles, Détail des parcours, Validation, Constats du moteur, Stock, Info, with the acceptance and summary.
    - PDF has "Rapport de validation".
  - Withdrawn by Revue B: the warning is open again, and the history has 2 rows.
  - Screenshots: project files `cablepath/e2e-2026-12-01-validation-dispositions/`.
- Windows: NOT RUN.

## Known issues
- Some domain finding messages are still English. They appear in validation text and exports.
- No approved/frozen takeoff revision yet, so errors only need the export go-ahead. That go-ahead is not recorded in the file.
- Edited sheet values are still not marked in the takeoff or exports.
- The top bar hides the drawing name at 1600 px.

## Next step
Ask Mubeen which comes next:
- §11 command palette;
- approved (frozen) takeoff revisions, where errors hard-block the export and the go-ahead is recorded;
- the small §10 leftovers: edited-value markers and type labels on the plan.
