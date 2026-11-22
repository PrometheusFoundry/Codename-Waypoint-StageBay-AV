# GIDEON handoff: measurement core, revamp stage 1 (2026-11-22)

- **Task ID:** REV-01 (revamp spec + 7A, stage 1)
- **Owner:** GIDEON (lead orchestrator, cloud session)
- **Date:** 2026-11-22
- **Branch / PR:** `claude/project-thread-e5eyjq`, draft PR (base `main`)
- **Status:** PARTIALLY VERIFIED (engine + tests VERIFIED in the cloud;
  WASM build and Windows NOT RUN)

## Objective
Start the revamp with the spec's first priority, accurate measurements in
both systems (7A), after assessing the existing app.

## Verified accomplishments
- Assessment and staged plan: `docs/revamp/assessment-2026-11-22.md`.
- `crates/domain/src/measure.rs` (new): `parse_length`, `format_length`,
  `LengthFormat`/`LengthStyle`/`Rounding`/`ImperialNotation`,
  `MeasurementSettings`, `DrawingScale`, `Calibration`. `LinearUnit` gains
  `Kilometre` and `Yard`.
- `app-dto::units::format_feet_inches` and `is_whole_sixteenth` delegate to
  the service (old formula kept only as a test reference: 20 000 values match).
- UI `parse_feet_inches` is now `parse_length_text` (alias kept), delegating
  to the service: slack min/max fields accept metric and named units.

## Files changed
- `crates/domain/src/lib.rs`, `crates/domain/src/measure.rs` (new),
  `crates/domain/tests/measure.rs` (new, 27 tests)
- `crates/app-dto/src/units.rs` (+1 regression test)
- `apps/desktop-ui/src/format.rs`, `apps/desktop-ui/tests/workspace_ui.rs` (+1 test)
- `docs/decisions/ADR-0004-measurement-service.md` (new)
- `docs/revamp/assessment-2026-11-22.md` (new), this handoff

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: VERIFIED,
  366 passed, 0 failed (was about 337 before; +29 new).
- `cargo clippy --workspace --all-targets -D warnings` and `cargo fmt --check`:
  VERIFIED clean (workspace minus the Tauri crate, which needs GTK system
  libraries not installed in this container: NOT RUN).
- WASM (`trunk build`) of the UI: NOT RUN (wasm32 target not installed here).
- Windows build and app run: NOT RUN (PC thread owns PC runs).
- No UI screen changed in this PR, so no screenshots.

## Decisions
- ADR-0004: canonical stays integer micrometres (exact for every metric and
  imperial unit), one measurement service, per-drawing scale never assumed.
- Spec 7A figures "80 ft 8.4 in" and "80 ft 8 3/8 in" for 24.6 m are not
  exact; tests use 80 ft 8.5 in / 80 ft 8 1/2 in (see ADR-0004).

## Model / agent usage
- GIDEON only (this session). No subagent, ORACLE, CRITIC or NVIDIA call.
- Skills: none invoked through the Skill tool; `verify` checks done by hand
  (tests, clippy, fmt). Obsidian/Graphify: BLOCKED from the cloud.

## Outstanding work / next actions
1. Stage 2: migration 6 for `MeasurementSettings` + per-drawing
   `DrawingScale`; `cad::trace` through `DrawingScale`; unit confirmation on
   import; settings screen; replace `UnitMode`.
2. Stage 3: calibration workflow on the canvas.
3. Stage 4: export unit choice.
4. Sheet log row for this milestone: not written (needs Mubeen's confirmation).
