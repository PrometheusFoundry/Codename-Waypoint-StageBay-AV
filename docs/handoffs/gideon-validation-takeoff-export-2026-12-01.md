# Handoff: validation in the takeoff and before export (revamp stage 12b, spec §10/§12/§14)

- Owner: GIDEON (cloud session)
- Date: 2026-12-01
- Status: VERIFIED in the cloud (tests, clippy, wasm32, real Tauri window on Linux, synthetic data). Windows NOT RUN.
- Objective: show the 12a validation where the operator works. That means the validation status per takeoff row (spec §4 bottom panel, §10 "clearly display unresolved or invalid records"), bulk validation (§10), and the validation summary before export with noncritical warnings never blocking (§12, §14).

## Verified accomplishments
- **Takeoff rows** (Takeoff page and the dock under the plan): a badge beside the cable id with the worst severity of that cable's issues (route or sheet line id), the count when more than one, and every message with its correction in the tooltip. No badge without an open project.
- **"Valider la sélection"** in the bulk bar: lists the ticked cables' issues (counts per severity, id, message, correction), or "Aucun problème…" for a clean selection. It reads the engine's live issues; nothing is computed in the UI.
- **Export (Rapports card and the aside under the takeoff):** "Validation avant export : N erreur(s) · N avertissement(s)".
  - Warnings only: noted ("ne bloquent pas l'export"), export enabled.
  - Errors: listed (first five) and the CSV/Excel/PDF buttons stay disabled until "Exporter malgré N erreur(s)" is ticked. The file stays a draft (exports are never approved today) and errored cables keep an empty length.
- `TakeoffCtl.issues`, `issues_for`, `worst` (UI helpers, counts only).

## Decisions
- Errors need an explicit go-ahead instead of a hard block, because every export today is a draft. A hard block belongs with approved (frozen) revisions, which don't exist yet.
- Validation per cable is a badge in the id cell, not a new column, so the group rows (10b) and the table width stay as they are.
- The selection export (10a) is not gated; it is a working extract.

## Files changed
- apps/desktop-ui/src/{takeoff,sections,shell,app,project_ui}.rs, style.css, tests/validation_takeoff.rs (new)

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: VERIFIED, 504 passed, 0 failed. New UI tests (3):
  - worst severity per cable, badges only on cables with issues, tooltip text;
  - the bulk bar's "Valider la sélection";
  - export: errors listed, buttons disabled, go-ahead box; warnings only: noted, buttons enabled.
- clippy `-D warnings` (workspace all targets; wasm32 `--features tauri`) and fmt: VERIFIED clean.
- Real Tauri window (release build), synthetic files:
  - venue + 3 traced cables: 3 badges in the dock;
  - after inventory and `pull9.csv`: a warning badge on all 6 rows;
  - C-001 + MON-09 ticked, "Valider la sélection": 0 errors · 3 warnings · 1 info, each listed. After XLR3 on C-001 its badge became info (joined reels);
  - Rapports: "0 erreur(s) · 6 avertissement(s)… ne bloquent pas l'export", CSV enabled;
  - second project with the synthetic unitless DXF and one traced route: chip "Validation · 2 err. · 2 avert."; Rapports lists both errors and CSV is disabled; after the go-ahead, CSV exported (1 cable, 1 unresolved).
  - Screenshots: project files `cablepath/e2e-2026-12-01-validation-takeoff-export/`.
- Windows: NOT RUN.

## Known issues
- Some domain finding messages are still English ("segment could not be measured", "2 cables joined end to end"); they appear in validation text.
- No dispositions yet (reviewer + reason to accept a warning, override history); no Validation sheet or column in the exported files; no approved/frozen export to hard-block.
- Top bar hides the drawing name at 1600 px (from 12a).

## Next step
12c: dispositions for warnings (reviewer, reason, timestamp, saved with history), and a validation status column plus Validation sheet in CSV/XLSX/PDF exports.
