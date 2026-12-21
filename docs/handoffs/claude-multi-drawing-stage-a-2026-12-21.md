# Handoff: several drawings per project, stage A (store + core ownership) — 2026-12-21
Owner: Claude (thread "Add menu keyboard navigation and drawing tabs"). Scope: ADR-0011 stage A only. ADR-0011 was merged by Mubeen (PR 149) with its open questions unanswered, so this stage keeps the conservative defaults (one cable, one drawing) and changes no behaviour.
Done: migration 22 adds `workspace_drawings` (ordered, seeded from the project's one drawing) and a plain-TEXT `drawing_source_id` on `traced_routes` and `shared_runs` (backfilled). `TracedRecord`, `SharedRunRecord` and `WorkspaceRecord` carry the new fields; the core stamps every route and run with the open drawing and writes a one-entry list when saving. The plan is still one live session, opening another DXF still replaces and retraces.
Decision: the two ownership columns have no foreign key so that the existing "rewind a migration" tests can drop them (SQLite cannot drop an FK column); `workspace_drawings.source_id` keeps its FK.
Files: `crates/project-store/src/{lib,workspace}.rs`, `crates/app-core/src/{workspace,plan}.rs`, tests in `project-store/tests/{workspace,persistence_edge_cases,showfile,showfile_departments}.rs`, `app-core/tests/plan_edge.rs`. New test: `a_version_19_project_gets_its_drawing_list_and_route_ownership`.
Checks: workspace tests excluding desktop-ui and the Tauri crate: 889 passed, 0 failed; clippy -D warnings and fmt clean on the same set.
NOT RUN: desktop-ui tests (no UI change), the Tauri crate (needs system GTK libraries absent in this cloud box), Windows, a project with two drawings (nothing creates one yet).
Agents: none besides the main session; no CRITIC review.
Next: stage B (open/activate/remove drawing commands, "Drawing" column, takeoff filter), then stage C (tab strip).
