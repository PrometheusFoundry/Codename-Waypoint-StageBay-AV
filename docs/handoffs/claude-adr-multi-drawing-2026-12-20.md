# Handoff: ADR-0011 several drawings per project — 2026-12-20
Owner: Claude (thread "Add menu keyboard navigation and drawing tabs"). Scope: the user chose "ADR first, then core + tabs" for drawing tabs. This PR is the ADR only (PROPOSED, AWAITING USER APPROVAL); no code.
Evidence read: `crates/project-store/src/lib.rs` (migration 5 `workspace` single row, `traced_routes`/`shared_runs` without a drawing column, `drawing_scales` per `source_id`), `crates/app-core/src/workspace.rs` (single `plan`, replace-and-retrace on opening another drawing), `apps/desktop-ui/src/shell.rs` (pane head shows the drawing name).
NOT RUN: any prototype of the migration. Agents: none besides the main session (no CRITIC review yet; recommended before acceptance).
Next: user approves or amends ADR-0011 (open questions at its end), then stage A (store migration + core, UI unchanged).
