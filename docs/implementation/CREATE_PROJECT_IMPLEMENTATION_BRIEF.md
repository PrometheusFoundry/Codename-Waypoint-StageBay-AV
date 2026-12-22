# StageBay — Create Project: implementation and acceptance brief

**Date:** 22 December 2026  
**Repository:** `PrometheusFoundry/Codename-Waypoint-StageBay-AV`  
**Primary working copy:** `C:\Users\m.ahmed\StageBay`  
**Scope:** Diagnose, complete, and verify the end-to-end named-project creation workflow.

## Mission

The operator cannot reliably finish **Create Project**. Trace the entire real workflow, reproduce the defect, identify its root cause, and implement the smallest complete correction. This is an implementation task, not a request for another proposal, mock-up, or architecture rewrite.

Trace:

**UI action → native destination picker → Tauri IPC → Rust workspace creation → project-store folder/database initialization → active workspace state → UI refresh → last-project persistence → restart/reopen.**

Do not assume the defect is visual or backend-only. The prior repository review was against public `main`; the current Windows working tree, branch, uncommitted changes, and real reproduction are authoritative.

## Product intent

StageBay is a local-first AV production engineering desktop application built with Rust, Tauri 2, and Leptos. A named `.cablepath` project is the persistent container for drawings, cable routes/takeoff, departments, equipment, signal flow, LED planning, cues, production records, and related data.

A successful New Project flow must:
1. Be reachable from the existing StageBay UI.
2. Open the native destination/name picker.
3. Let the operator choose a new project destination and name.
4. Create a valid `.cablepath` project folder and its expected data/database structure.
5. Make that project active immediately without restarting.
6. Update the project indicator/title and all project-aware pages.
7. Show a genuinely empty project state, not stale state from the previous project or demo.
8. Persist the last named project only after successful creation.
9. Reopen the created project on the next application start.
10. Give clear feedback for cancellation and failure.

## Initial repository map (verify against local HEAD before editing)

The following paths and behavior were observed on the public `main` branch during the initial audit. They are investigation leads, not proof that the current local checkout is identical.

| Area | File / symbol | Initial observation |
|---|---|---|
| UI action | `apps/desktop-ui/src/app.rs`, around lines 547–630 | `ProjectAction::New` selects `pick_path("new-project")`, invokes `ws_create`, then saves last project, sets active path, and applies returned workspace state. |
| Scratch-to-named save | `apps/desktop-ui/src/app.rs`, around lines 799–835 | Separate callback invokes `ws_save_scratch_as`; preserve this distinction. |
| Project UI | `apps/desktop-ui/src/project_ui.rs` | Saved-project controls and project-facing state handles. |
| Native picker / backend | `apps/desktop-tauri/src-tauri/src/lib.rs` | `pick_path` handles `"new-project"` with a native save dialog and suggested `Projet.cablepath`; `ws_create` creates a `ProjectWorkspace`. |
| IPC helper | `apps/desktop-ui/src/api.rs` | `ws_path_args` serializes `{ "path": path }`. |
| Project core | `crates/app-core/src/workspace.rs` | `ProjectWorkspace::create` delegates to project-store creation and builds an empty workspace. |
| Persistence | `crates/project-store/src/lib.rs` | Project creation makes a directory atomically and rejects an existing destination; errors include `AlreadyExists` and `ParentMissing`. |
| Scratch storage | `crates/app-core/src/scratch.rs` | Scratch is separate; save-as copies scratch to a named destination and retires scratch only after successful open. |

### Important design question

The observed native picker is a **save-file dialog** suggesting a `.cablepath` path, while project-store creates a **directory** at that path. This may be an intentional folder-project convention. Do not change the project format, picker type, or path extension based on assumption. Reproduce the behavior on Windows and inspect project-store tests, path rules, and existing projects first.

## Read before editing

1. `CLAUDE.md`, `AGENTS.md`, and `docs/governance/skills.md`.
2. Architecture and accepted ADRs relevant to project/workspace lifecycle, storage, and startup restoration.
3. The newest relevant files in `docs/handoffs/`, especially:
   - `claude-ui-independent-workspaces-2026-12-22.md`
   - `claude-ui-shell-rework-2026-12-22.md`
   - `claude-ui-data-pages-2026-12-22.md`
   - `claude-ui-reopen-last-project-2026-12-20.md`
4. Relevant source files and tests listed above, plus startup/last-project modules and Tauri dialog configuration.

Some older documentation may reference historical CablePath names or paths that no longer exist. Verify paths. Do not treat an old handoff as proof of current behavior.

## Mandatory investigation (report findings before code changes)

1. Run and report:
   - `pwd`
   - `git status --short --branch`
   - `git branch --show-current`
   - `git log -8 --oneline`
   - `git remote -v`
2. Establish whether local branch is ahead/behind/diverged from its remote. Preserve all uncommitted changes. Do not reset, clean, stash-drop, or overwrite user work.
3. Identify every current UI entry point for New/Create Project and how each is wired.
4. Trace the exact selected path from dialog return value through Leptos and Tauri IPC into `ProjectWorkspace::create`.
5. On Windows, inspect actual dialog return values: cancellation, extension handling, paths with spaces/non-ASCII, and file-vs-directory semantics.
6. Inspect path normalization, extension validation, parent validation, existing-destination behavior, permissions, and partial-failure cleanup in project-store.
7. Verify that a successful backend result is applied to every relevant UI signal/page and clears stale state.
8. Verify last-project preference writes happen only after successful creation and startup restoration opens that exact project.
9. Inspect current tests and add regression coverage at the boundary where the defect exists.
10. Reproduce the user's failure. Record exact steps, inputs, output/error, platform, and logs. Do not invent a root cause.

If it cannot be reproduced, say so. Add a focused test only where source evidence supports the suspected failure. Mark unverified behavior honestly.

## Non-negotiable safety and behavior

- **Never overwrite or silently reuse an existing project.**
- Do not close, replace, delete, retire, or mutate the active project until the new project has been successfully created and validated.
- Cancelling the picker must leave the active project, UI, scratch state, and last-project preference unchanged.
- A creation error must preserve the currently active project and show the actual actionable error.
- Do not silently fall back to a demo or scratch project after a named-project creation failure.
- Do not report success until the backend returns a valid workspace state and the UI applies it.
- Preserve the separation between `ws_create` (new empty named project) and `ws_save_scratch_as` (save current scratch work as named project).
- Preserve scratch behavior and the existing policy that old scratch folders are retained unless an accepted design says otherwise.
- Keep the shipped application local/offline. No hosted AI, paid APIs, accounts, telemetry, cloud dependencies, or required network calls.
- Use synthetic fixtures only. Never commit client drawings, pull sheets, equipment lists, or production data.
- Do not add a competing project-creation system, new database, or project format without a compelling documented reason and accepted ADR.

## Acceptance criteria

### A. Successful new project
- Launch the actual Windows StageBay desktop app.
- Trigger New Project from the real UI.
- Choose a new destination and a project name.
- Confirm the expected `.cablepath` folder structure and SQLite database/schema are created.
- Confirm backend returns a valid workspace state.
- Confirm project becomes active immediately.
- Confirm title/project indicator shows the correct identity.
- Confirm the workspace is empty and no old/demo data leaks into it.
- Confirm no unrelated project or scratch folder was changed.

### B. Project-wide state
- Navigate Project, Cable Path, Production, System design, Video & LED, Cues, Library, and other project-aware pages.
- Each page shows the new project's correct empty state or its actual data.
- Where useful, add a harmless synthetic test item/drawing, verify it belongs to the new project, then close and reopen to confirm persistence.
- Confirm scratch remains usable when no named project is open.

### C. Last-project round trip
- Successful creation updates the remembered last-project path.
- Restart the desktop app and confirm it reopens the created project.
- Missing/moved project behavior gives a useful notice and follows existing preference policy.
- A cancelled or failed create does not replace the last successful path.

### D. Failure and cancellation
Test or deterministically cover:
- User cancels native picker.
- Destination already exists.
- Parent directory missing (if reachable through UI).
- Path containing spaces and non-ASCII characters.
- Read-only/inaccessible destination where practical.
- Backend creation failure.

For every failure/cancel case: no data loss, no overwrite, no false success, clear feedback, and the previously active project remains active.

### E. Windows-specific acceptance
Windows is the primary target. Test the native picker and filesystem using the actual Windows Tauri desktop app. Browser-only, Linux, or WASM checks do not prove native Windows dialog behavior. If unavailable, mark Windows acceptance **NOT RUN**.

## Implementation constraints

- Make the smallest coherent end-to-end fix.
- Preserve Rust / Tauri 2 / Leptos architecture and existing core/store boundaries.
- Keep domain and persistence behavior in core/store; UI concerns in UI.
- Keep IPC argument names and Tauri command mapping consistent.
- Preserve project schema migrations, backups, archive behavior, and existing data.
- Add deterministic regression tests for path rules, existing destination rejection, parent validation, active-workspace preservation, success state switching, cancellation, and last-project persistence as appropriate.
- Include a UI-level test for the real action-to-command flow, not only a trivial helper assertion.
- Update relevant docs if intended behavior changes. Add a new dated handoff; never overwrite another worker's handoff.
- Work on a branch. Never force-push. Do not commit or publish without following current repository workflow and the user's instructions.

## Verification

Determine the repository's actual workspace/package layout, then run the relevant equivalents of:

```powershell
cargo fmt --check
cargo test --workspace --no-fail-fast
cargo clippy --workspace --all-targets -- -D warnings
```

Also run the actual Tauri Windows build and launch path used by this repository. If platform-specific workspace members prevent a full run, report exact commands, pass/fail counts, and what was not run. Do not disguise partial checks as a full pass.

## Required delivery report

1. **Root cause:** exact explanation with file/function references and reproduction evidence.
2. **User-visible result:** what happens now when Create Project is used.
3. **Files changed:** concise list and rationale.
4. **Tests:** exact commands, platform, and pass/fail counts.
5. **Manual acceptance:** exact steps performed in the real desktop app.
6. **Limitations:** anything not verified, especially Windows.
7. **Handoff:** new dated `docs/handoffs/<worker>-YYYY-MM-DD.md` with scope, decisions, files, checks/outcomes, known issues, remaining work, and exact next step.
8. **Git state:** branch, commit(s), working-tree state.

Use status labels honestly: `VERIFIED`, `PARTIALLY VERIFIED`, `UNVERIFIED`, `BLOCKED`, `FAILED`, `NOT RUN`.

## Start instruction

Begin by auditing the current local checkout and reproducing the user's Create Project failure. Give a short evidence-based diagnosis before editing. Then implement and verify the complete workflow. Do not spend the session polishing unrelated pages, reorganizing architecture, or adding new features. If the entry point is missing, disconnected, or partially wired, restore it using the existing architecture and explain why the existing path was insufficient.

**Definition of done:** an operator can create a named StageBay project from the real Windows desktop UI, the project opens immediately with correct state, persists across restart, and cancellation/failure cannot damage the project already in use.
