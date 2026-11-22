# CRITIC review DT-022: core flow backend (recorded by GIDEON)

- Owner: CRITIC (read-only critic subagent; model not self-reported in the
  report). Recorded by GIDEON because CRITIC cannot write files.
- Date: 2026-11-20. Scope: commits after d40fd3e on claude/project-thread-8wvmeg
  (engine ADR-0003, project-store migration 5, app-core workspace, Tauri ws_*).
- Method: code reading only (CRITIC could not run git or cargo). Status of the
  review itself: VERIFIED as received; each finding re-checked by GIDEON.

## Findings and disposition

| # | Severity | Finding | Disposition |
|---|---|---|---|
| 1 | Important | Slack revision restarted at 1 after remove + re-add; `INSERT OR IGNORE` hid the new content in the history | FIXED: revision = max(live, highest ever, from history) + 1 (`SlackSettings` marks, `slack_revision_marks`). Test `a_removed_then_re_added_slack_policy_gets_a_new_revision` |
| 2 | Important | Export left out unrestored routes | FIXED: one cable list (`ProjectWorkspace::cable_list`) feeds the screen and every export; unrestored and untraced pull-sheet lines are unresolved rows with `ROUTE_NOT_RESTORED` / `ROUTE_NOT_TRACED`. Test `exports_include_routes_that_could_not_be_restored` |
| 3 | Important | A failed save kept the in-memory change | FIXED: `commit()` reloads the last saved state on failure and reports "NON enregistrée (annulée)". Not unit-tested (needs an injected store failure) |
| 4 | Important | Repair path could leave a writable copy / `.partial` on error | FIXED: read-only flag restored and `.partial` removed on error. `repaired` flag in `Registration` NOT done (minor) |
| 5 | Minor | Deleting the highest C-nnn let the id be reused | FIXED: persisted `next_route_number` high-water mark. Test `a_deleted_last_id_is_never_reused_even_after_reopening` |
| 6 | Minor | No notice when a different drawing re-traces routes | FIXED: notice on drawing change |
| 7 | Minor | Default family stored as "" could collide | FIXED: CHECK on `slack_policies.family` |
| 8 | Minor | `approved_date` not validated as a date | OPEN (UI pre-fills today; engine only needs non-empty) |
| 9 | Minor | French slack label inside the domain crate | OPEN (accepted for now: labels are display text; code + rule id + revision carry the trace) |
| 10 | Minor | Clock failure stamped exports 1970 | FIXED: `utc_now` returns an error |
| 11 | Minor | exists-then-rename TOCTOU on export names | FIXED: hard-link to a free name (fails if it exists), no overwrite possible |
| 12 | Minor | Sync Tauri commands hold the mutex while parsing a DXF | OPEN (performance; revisit with real drawings) |

Found correct by CRITIC (reasoning): slack rounding/clamping, join_fewest
optimality and pruning (no counter-example), summarize, migration 5
transactionality, export file-name sanitizing, open() keeps unrestored routes.

Note: migration 5 was edited after first push (planned_cables, next_route_number,
pullsheet_source_id, family CHECK). It is unreleased (PR #21 is a draft, no
project was created with it outside tests).
