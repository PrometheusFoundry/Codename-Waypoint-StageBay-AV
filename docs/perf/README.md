# Performance investigation (2026-12-25)

Method: sampling flame graphs (`pprof` crate, 997 Hz) of release builds on a synthetic
tray grid DXF (`gen_synthetic_grid_dxf.py <G> <out.dxf>`; G=150 gives an 8.4 MB file, 49,200
paths, 3,215 equipment blocks, 2,046 texts). Scratch harness lived outside the repo.
Synthetic data only; the real 85 MB DWG was not available in this environment.
Timings: one machine, one run per figure unless noted, so treat +-10% as noise.

## Ranked bottlenecks (G=150, before)
| # | Hotspot | Before | Status | After |
|---|---|---|---|---|
| 1 | `trace_route`: linear node lookup + O(V^2) Dijkstra (flame: `Network::shortest`, `Network::node`) | 947 ms | FIXED | 24 ms |
| 2 | `trace_route`: builds every snap point id (`format!` per vertex) to resolve two picks | 24 ms | FIXED (`Plan::find_snap_point`) | 13-14 ms |
| 3 | `parse_dxf`: 83% inside third-party `dxf` crate reader | 220 ms | not ours; LTO gives about -14% (see below) | 190-215 ms |
| 4 | `build_view`: 84% inside `acadrust` DXF reader (plus a `bytes.to_vec()` copy) | 205 ms | not ours; LTO about -10% | 171-198 ms |
| 5 | `plan_dto` / `snap_points`: `format!` of every vertex id (75% of plan_dto) | 25 / 14 ms | open, needs DTO ids lazily or cached | |
| 6 | Release profile: no `[profile]` section anywhere (no LTO, codegen-units 16) | | PROPOSED, not applied | |

G=60 (1.3 MB): trace_route 30.1 -> 2.0 ms.

## Release profile experiment (native, G=150)
`lto = "fat"`, `codegen-units = 1`: parse_dxf 215 -> 189 ms, build_view 198 -> 171-178 ms,
plan_dto 26 -> 21 ms, trace 13.6 -> 12.5 ms. Cost: fat-LTO release build took 4m14s here
(vs about 2m10s) and needs more memory, which matters on the PC. Not applied; wasm UI build
and Tauri bundle not measured.

## Not measured
Real DWG files, Leptos/wasm render, show file load, startup, database paths.
