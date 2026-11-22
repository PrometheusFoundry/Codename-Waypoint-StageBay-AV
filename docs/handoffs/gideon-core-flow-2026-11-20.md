# GIDEON handoff: core flow end to end (2026-11-20)

- **Owner:** GIDEON (lead orchestrator, cloud session)
- **Date:** 2026-11-20
- **Branch / PR:** `claude/project-thread-8wvmeg`, draft PR #21 (base `feat/stock-inventory`)
- **Scope:** user asked (2026-11-19) to stop the demo and make the real flow work:
  project → import drawing / pull sheet → trace → slack + stock → review/edit → export.

## Files changed (summary)
- `crates/domain`: slack policy (bp %, min/max, approval), JoinFewest stock joins (max 8 pieces), STOCK_JOINED. Tests `tests/slack_join.rs` (16).
- `docs/decisions/ADR-0003-slack-percent-and-cable-joins.md` (new).
- `crates/app-dto`: joined stock DTO, workspace/pull-sheet/export DTOs, notes and sheet length on routes.
- `crates/app-core`: `rules.rs` (slack settings with revision marks), `workspace.rs` (ProjectWorkspace), plan picks/notes, exports. Tests `rules_session.rs`, `workspace_flow.rs`.
- `crates/project-store`: migration 5 (workspace, traced routes/picks, planned cables, slack policies + append-only history), `workspace.rs`, repair path for damaged registered copies.
- `crates/pullsheet` (new): CSV pull-sheet parser, mapping, diff.
- `crates/export` (new, FORGE DT-020 + GIDEON): CSV / XLSX / PDF; Notes and sheet-length (evidence only) columns.
- `apps/desktop-tauri`: `ws_*` commands, `utc_now()`.
- `apps/desktop-ui` (FORGE DT-021): project workspace screens.
- `scripts/e2e/`: WebDriver scripts for the real Tauri window (no data committed).

## Decisions
- ADR-0003 (slack, joins). Slack applied only when approved; joins flagged as warnings with coupler count.
- Synthetic metric catalog CAT-2026-01 is demo-only; a real drawing cable with no type is STOCK_CATALOG_MISSING (unresolved, never guessed).
- Sheet length from a pull sheet is evidence only; never used as a calculated length.
- Route ids are never reused (high-water mark).

## Agents and skills actually invoked
- FORGE (`forge` subagent) ×2: DT-020 export, DT-021 workspace UI. VERIFIED by GIDEON re-running tests.
- CRITIC (`critic` subagent) ×1: DT-022 core-flow review. Findings 1–7, 10, 11 fixed; 8, 9, 12 open (see that handoff).
- ORACLE: not invoked. NVIDIA: not reachable from cloud, not invoked.
- Skills via the Skill tool: none (`verify`, `code-review` NOT RUN as skills; equivalent checks done by hand below).

## Checks and outcomes
- `cargo test --workspace`: VERIFIED, 327 passed, 0 failed.
- `cargo clippy --workspace --all-targets -- -D warnings`: VERIFIED clean. `cargo fmt --check`: clean.
- XLSX opened with openpyxl (5 sheets); PDF parsed with pdftotext (Letter landscape): VERIFIED.
- Real Tauri window E2E on Linux (Xvfb + tauri-driver), synthetic inputs: VERIFIED. Screenshots in project files `cablepath/e2e-2026-11-20/`.
- Windows build/installer: NOT RUN. Excel/Acrobat open: NOT RUN. Real client files: BLOCKED (B1, needs authorised sanitized sample).
- Sheet update log: BLOCKED from cloud (needs PC + typed approval for row inserts).

## Known issues
- UI: Notes column clipped at narrow widths; sidebar "Dernière sauvegarde : aucune" not updated; unresolved STOCK_CATALOG_MISSING lines hide the measured length in the table; export enabled only once a drawing exists.
- CRITIC open findings 8, 9, 12.
- Stacked PRs #16–#19 await the user's merge decision.

## Remaining work
- Windows run on the PC, open exports in Excel/Acrobat.
- XLSX pull-sheet import (M2.1), cable-list filter/sort/bulk (M4.1), approval/frozen revision flow.

## Exact next step
Get the user's answer on merging #16→#19, then retarget PR #21 and run the Windows build on the PC.

## Update 2026-11-22
- User approved and GIDEON merged #16 → #19 into main (merge commits). PR #21 retargeted to main; main merged in with no content change.
- PR #20 (parallel ADR-0003 joins from another thread) conflicts with #21. User chose "Keep #21, port #20's extras". Ported: 10 cross-check tests (`crates/domain/tests/join_crosscheck.rs`, all agree with this engine), joint count in route details ("N tourets joints : … (rev, 1 raccord)" and a "Câbles joints" trace line, using the existing "raccord" vocabulary), joined margin wording in the inspector, engine version 0.2.0 (fixtures and render test). #20 left open until its thread confirms with the user.
- Checks: `cargo test --workspace` 337 passed, 0 failed; clippy `-D warnings` (all targets + wasm tauri UI) clean; fmt clean. Tauri window E2E not re-run for these display-only changes (NOT RUN).

## Update 2026-11-22 (Windows run on the PC, then fixes)
Windows run at ddb4aad (Remote Control on the user's PC, worktree `C:\Users\m.ahmed\CablePath-AV-pr21`, -j 1 for memory):
- Tests: 336 of 337 passed. FAILED: `inventory_session::preview_path_reads_a_csv_without_changing_it`. `canonicalize()` gives `\\?\C:\…` and the `starts_with(r"\\")` check refused it as a network path.
- Build: trunk + `cargo tauri build` VERIFIED; NSIS and MSI installers produced. The release exe starts and renders (Engine 0.2.0).
- Smoke test through `ProjectWorkspace` (not UI clicks): synthetic DXF, trace RACK-01 → SPK-L, CSV/XLSX/PDF exported. The XLSX opens in Excel with no repair prompt, and the PDF opens. VERIFIED.
- Icon: exe and window VERIFIED. NSIS installer FAILED (default icon). Taskbar UNVERIFIED. Start menu NOT RUN (no install).
- A second copy of the app crashed on the shared WebView2 profile (HRESULT 0x8007139F) while an older debug build was running.

Fixes in this commit:
- `app-core::is_remote_path` checks the path prefix. It allows `C:\` and `\\?\C:\`, and refuses UNC, `\\?\UNC\` and device paths. Used by the inventory and pull-sheet path checks. Tests: a cross-platform test, plus a `#[cfg(windows)]` test that has not run on Windows yet. `check_project_path` keeps refusing verbatim paths on purpose.
- `tauri.conf.json`: `bundle.windows.nsis.installerIcon`.
- Cargo.lock refreshed for domain 0.2.0.
- New dependency `tauri-plugin-single-instance =2.5.5`. Purpose: a second launch focuses the running window. License Apache-2.0 OR MIT. Official Tauri plugin, works offline (local IPC only), maintained with Tauri 2.
- Cloud: `cargo test --workspace` 338 passed, 0 failed; clippy and fmt clean. Windows re-run pending.
