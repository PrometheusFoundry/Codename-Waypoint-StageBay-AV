# Handoff: takeoff grouping and inline editing (revamp stage 10b, spec §10)

- Owner: GIDEON (cloud session)
- Date: 2026-11-30
- Status: VERIFIED in the cloud (tests, clippy, wasm32, real Tauri window on Linux, synthetic data). Windows NOT RUN.
- Objective: spec §10 "Grouping" and "Inline editing", on top of stage 10a (sort, multi-selection, bulk type, selection export).

## Verified accomplishments
- **Core** (`crates/app-core/src/grouping.rs`, new, pure):
  - `takeoff_groups(routes, core)` groups the cable list by `type`, `from`, `to` and `status` (`unresolved`, `untraced`, `resolved`). Each line is in exactly one group per grouping; ids keep cable-list order.
  - Each group carries a `TakeoffSummaryDto` computed with `summarize` over that group's results only. The UI adds no lengths.
  - Value groups come in order of first appearance, lines without a value last; status groups are always unresolved, untraced, resolved (empty ones left out).
  - `WorkspaceStateDto.takeoff_groups` (`#[serde(default)]`), filled by `state()` from the same `cable_list_parts` as the cable list, so every saved change (route, type, sheet) updates the groups in the same state.
- **UI:**
  - Takeoff page: "Grouper par" (Aucun, Type de câble, De, À, Statut), shown only with an open project (groups come from the core).
  - Group header rows: title ("Sans type", "Non tracés"…), count ("2 affiché(s) sur 3 câbles" under filter/search), core total and stock pick list for the group, unresolved count; catalog revisions in the stock cell's tooltip. Value groups in natural order on screen.
  - Fold/unfold per group. The header checkbox ticks only rows actually shown (folded groups excluded).
  - Grouping choice and folded groups live in the workspace signals: they survive the screen rebuild after an edit.
  - Inline editing on traced rows: cable type select (saves at once through the same all-or-nothing core command as the bulk bar, one cable; "—" clears) and notes field (saved on blur or Enter, only when changed). Clicks in those cells do not open the plan. Untraced/unrestored rows stay read-only (their values are sheet values, edited in the pull sheet review, 9f).
  - Dock under the plan unchanged (flat list).

## Decisions
- Status grouping uses the core's `is_resolved()` and the traced flag, not a UI rule, so the group totals and membership agree.
- Group totals ignore filter and search (the count says how many are shown); same rule as the project total in the dock footer.
- Type groups mix traced routes' families and untraced sheet lines' type text: both are "the cable's type" as the project knows it today.

## Files changed
- crates/app-dto/src/lib.rs (`TakeoffGroupDto`, `WorkspaceStateDto.takeoff_groups`)
- crates/app-core/src/{grouping.rs (new), lib.rs, workspace.rs}, crates/app-core/tests/takeoff_grouping.rs (new)
- apps/desktop-ui/src/{app,sections,shell,takeoff,workspace_state}.rs, style.css, tests/takeoff_grouping.rs (new)

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: VERIFIED, 493 passed, 0 failed. New:
  - core (1): every grouping covers each line once; type groups and order; status order; core totals equal to the group's results; groups follow a type change at once;
  - UI (4): natural group order and status order, titles; group rows with core total/stock, fold hides only that group's rows; inline type/notes only on traced rows, current type offered; group choice only with an open project.
- clippy `-D warnings` (workspace all targets; wasm32 `--features tauri`) and fmt: VERIFIED clean.
- Real Tauri window (release build), synthetic venue DXF, 3 traced cables, synthetic inventory, `pull9.csv`:
  - 3 inline type selects and 3 notes fields (traced rows only);
  - XLR3 set inline on C-001 and C-002: both resolved (131' 2 13/16"); note "Passe par la trappe 3" saved on C-003;
  - by type: SDI (1), XLR3 (4, 262' 5 5/8", 2 × 50' · 2 × 100', 2 non résolus), Sans type (1); after setting C-003 inline the grouping stayed on type and XLR3 became 5 câbles, 285' 5 1/4";
  - XLR3 folded: only PJ-01 shown; header box ticked 1 cable;
  - by status: Non tracés (3), Résolus (3, 285' 5 1/4"); with search "SPK": "1 affiché(s) sur 3", "2 affiché(s) sur 3";
  - by À: PJ-01, SPK-L, SPK-R, Sans destination (À);
  - a row click still opens Plans with route details. No alerts.
  - Screenshots: project files `cablepath/e2e-2026-11-30-takeoff-grouping/`.
- Windows: NOT RUN.

## Known issues
- No group subtotals in exports yet (exports are flat lists).
- Inline editing does not cover De/À (10c) or untraced sheet lines.
- Drawing labels still show the type only in route details (no type label on the plan).

## Remaining §10 work
- 10c: bulk De/À editing for sheet lines (as manual edits, 9f); bulk validation once §12 exists; drawing type labels.

## Next step
Stage 10c, or §12 validation engine first if Mubeen prefers (bulk validation depends on it).
