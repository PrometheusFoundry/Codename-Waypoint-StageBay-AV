# Handoff: free route points (revamp stage 6a)

- Owner: GIDEON (cloud session)
- Date: 2026-11-22
- Status: VERIFIED in the cloud (tests, clippy, wasm32, real Tauri window on Linux). Windows NOT RUN.
- Objective: spec §6, routes are no longer limited to snap points.

## Verified accomplishments
- `cablepath_app_dto::picks`: a pick is a snap id or a free point `p:<x>,<y>` (drawing units, rounded to 1/1000 unit, shortest round-trip f64 text, so parsing is exact).
- `cad::trace_route` resolves free points; legs to or from a free point are straight ("ligne directe") unless both ends sit on the tray network. Malformed ids are refused (`UnknownSnapPoint`).
- No schema change: free ids are stored in `traced_picks.snap_id` like any pick and re-traced on open.
- Canvas (Parcours): a click on empty drawing adds a free point (square marker); Shift keeps the leg horizontal or vertical from the previous point (`canvas::ortho`).

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: VERIFIED, 404 passed, 0 failed (+4: picks round-trip, app-core trace/save/reopen 3-4-5 = 7000 mm, ortho, free markers).
- clippy `-D warnings`, fmt, wasm32 check: VERIFIED clean.
- Real Tauri window (scratch synthetic arc DXF): snap → tray vertex → Shift free point; measured `21' 3 15/16"↑` (6500 mm); after reopening the project the route and length are restored, no alerts.
- Windows: NOT RUN.

## Files changed
crates/app-dto/src/{lib,picks}.rs, crates/cad/src/lib.rs, crates/app-core/tests/free_points.rs (new), apps/desktop-ui/src/{plan,canvas,workspace}.rs, style.css, tests/{canvas,render}.rs.

## Next actions
Stage 6b: edit a traced route (move/insert/delete points), then shared segments and the cable library.
