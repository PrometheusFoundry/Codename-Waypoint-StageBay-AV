# Handoff: measure arcs (polyline bulges) on tray runs

- Owner: GIDEON (cloud session)
- Date: 2026-11-22
- Status: VERIFIED in the cloud (tests, clippy, real Tauri window on Linux). Windows NOT RUN. Real AutoCAD LT drawings: BLOCKED (no authorised sample).
- Objective: a traced route through a curved tray span was left unresolved; measure it exactly from geometry.

## Verified accomplishments
- `cad::span_length(a, b, bulge)`: arc length `c·θ / (2·sin(θ/2))`, `θ = 4·atan(|bulge|)`, in drawing units; then the drawing scale converts it like any span (same nearest-µm rounding as straight spans).
- Network edges carry the signed bulge per direction; the shortest walk returns per-step bulges.
- Source reference notes arcs: "chemin <handles> (dont 1 arc)".
- `cad::span_points` tessellates arcs for drawing only (route polyline and drawn paths via `display_points`); snap points and lengths use the real vertices.

## Verification
- `cargo test --workspace --exclude cablepath-desktop-tauri`: VERIFIED, 400 passed, 0 failed (+3 tests in crates/cad/tests/arcs.rs).
- Hand calculation (fixtures/synthetic/dxf/EXPECTED.md): ballroom route (0,0)→(10000,4000) with a bulge-1 half circle = 4000 + 2000π + 6000 mm = 16 283 185 µm: VERIFIED exactly.
- clippy `-D warnings`, fmt: VERIFIED clean.
- Real Tauri window (scratch synthetic DXF with the same geometry on AV-TRAY, not committed): route drawn along the curve, measured `53' 5 1/8"↑` (16.283 m).
- Windows: NOT RUN.

## Files changed
crates/cad/src/lib.rs, crates/cad/tests/arcs.rs (new), docs/roadmap.md (M2.3 note).

## Next actions
Stage 6: routing model (§6: free points, editing, shared segments) and the cable library (§8).
