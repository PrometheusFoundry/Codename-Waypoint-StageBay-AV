# Handoff: plan tracing in the desktop app (M2.3, second slice)

- Owner: GIDEON (cloud session)
- Date: 2026-11-17
- Scope: wire DXF plan opening and cable path tracing into the Tauri shell so the operator can run the demo in the Windows app.

## Files changed
- `crates/app-core/src/plan.rs` (new): `PlanSession` (demo drawing built in, or `open_dxf(path)` read-only with checks: absolute, `.dxf`, file, ≤ 256 MB), `trace`, `undo_last`, `state()`; implements `ProjectSource`, so totals come from `snapshot` → domain `summarize`.
- `crates/app-core/src/lib.rs`: `AppError::Plan`, `pub mod plan`. `Cargo.toml`: depends on `cablepath-cad`.
- `crates/app-dto`: `PlanStateDto { plan, synthetic, route_layers, traced, snapshot }`.
- `apps/desktop-tauri/src-tauri/src/lib.rs`: commands `open_demo_plan`, `open_dxf`, `trace_plan_route`, `undo_plan_route`, `close_plan`; state `Mutex<Option<PlanSession>>`.
- `apps/desktop-ui`: `api::plan_command`, `close_plan`, `open_dxf_args`, `trace_args`, `parse_plan_state`; `plan::PlanToolbar`; Tauri `App` shows the open drawing with its traced routes.
- Tests: `crates/app-core/tests/plan_session.rs` (4), `apps/desktop-ui/tests/render.rs` (+2).

## Decisions
- Traced routes are in memory only (lost when the drawing or app closes). Saving them in the project store is the next slice.
- Route layers fixed to `AV-TRAY` until layer mapping (M2.5). A real drawing with other tray layer names traces direct lines only.
- No file dialog plugin: the DXF path is typed (same pattern as the project path), keeping the capability list empty.

## Checks
- VERIFIED: `cargo test --workspace` (except the Tauri crate, which has no tests), `cargo clippy --workspace --all-targets -D warnings` (Tauri crate included; GTK/WebKit dev packages installed in the cloud container), UI wasm clippy for `demo` and `tauri`, `cargo fmt --check`.
- NOT RUN at handoff time: Windows build and window check on the PC (next step).

## Known issues / remaining work
- Persist traced routes and register the DXF as a source (M1.3 `register_source`).
- Layer mapping UI, arcs, DWG spike (ACadSharp).

## Next step
On the PC: pull `feat/tauri-plan-tracing`, `cargo tauri dev` (or build), click "Plan de démo", trace RACK-01 → SPK-L, RACK-01 → SPK-R and RACK-01 → PJ-01, and expect 87.000 m.
