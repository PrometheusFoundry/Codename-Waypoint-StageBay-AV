# Handoff: Cable Path department pop-up (slice 1)

Owner: Claude (thread "Redesign Cable Path by department"). Date: 2026-12-26.

## Scope
Finishing a new cable path now opens a pop-up: one coloured button per department
(number keys 1 to 9), plus "Other…" with a free-text name and colour. Escape goes
back to the trace. Existing departments, colours, grouping and bulk assign
(ADR-0012, migration 26) are unchanged. No migration.

## Files changed
- `crates/project-store/src/cable_departments.rs`, `lib.rs`: `ensure_cable_department`.
- `crates/app-core/src/workspace.rs`: `trace_in_named_department` (validates, reuses an existing key, else creates).
- `apps/desktop-tauri/src-tauri/src/lib.rs`: command `ws_trace_named_department`.
- `apps/desktop-ui`: `DepartmentPrompt` (department_ui.rs), `app.rs` wiring, `api.rs`, `workspace_state.rs` (`dept_prompt`), style, English texts.
- Tests: `crates/app-core/tests/departments.rs` (new test), `apps/desktop-ui/tests/department_prompt.rs`.

## Checks
- app-core and project-store tests: VERIFIED pass (Linux).
- desktop-ui SSR tests department_prompt and i18n: VERIFIED pass. wasm32 `cargo check`: VERIFIED.
- Tauri crate compile: NOT RUN (gdk-3.0 missing in the cloud container). The new command is a 5-line wrapper.
- Real window click-through, Windows, macOS: NOT RUN.

## Known issues / decisions
- The seeded "Audio" department is shown as Audio, not "Sound"; rename is a one-line seed change if wanted.
- Cabling list per department and category: owned by the needs thread (ADR-0015, `ws_cable_needs`); the page that shows it is next here.

## Next step
Slice 2: easy regroup view (move cables between departments in one click); slice 3: cabling-list page on `ws_cable_needs`.

## Storage & Cleanup Report
- Disk before: 9.1G used, 60G avail (cloud). After: NOT RUN (measured at PR time only).
- Build artifacts removed: none. Cleanup intentionally skipped: `target/` kept for rebuild time.
- Remaining oversized directories: UNVERIFIED. Recommended: none.

## Slice 2: regroup list (PR on branch claude/cable-path-regroup-1)
Plan pane, Departments section: "Unassigned / All" switch, one row per traced cable with one coloured square per department (one click assigns, one save, all or nothing through the existing bulk assign), and an "All of these →" row of squares for the whole shown list. UI only, no migration, no new command.
Checks: desktop-ui tests (all pass) incl. `department_prompt.rs`, wasm32 check pass. NOT RUN: real window.
Slice 3 (cabling list page) waits for the needs thread's `ws_cable_needs` (not on main yet).
