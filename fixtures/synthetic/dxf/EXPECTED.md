# Synthetic DXF fixtures: hand-calculated expectations

All geometry is fabricated by `scripts/generate_synthetic_dxf.py` (ezdxf 1.4.5).
No real venue or client data. Regenerating changes timestamps/handles inside the
files, so the checksums below identify the committed copies.

| File | SHA-256 |
|---|---|
| synthetic-ballroom-mm-r2018.dxf | f9147af51498b7c6bf2e21de9937c2891b56b9693ab60fde59504804ae963c93 |
| synthetic-ballroom-r12-no-units.dxf | a6c04a159424be30f0b829aed8f32ad053409fc80ec8172c6d62cbbd81807725 |
| synthetic-unitless-r2018.dxf | 06f5fe32a9f8ca971bdad43519bfe119aa80c891bb899ea4248624a0bbcd3417 |

## synthetic-ballroom-mm-r2018.dxf

DXF R2018 (AC1032), `$INSUNITS = 4` (millimetres), `$MEASUREMENT = 1`.
Layers: `A-WALL`, `AV-EQUIP`, `AV-CABLE-ROUTE`. Blocks `AV_RACK` (TAG, DESC) and
`AV_SPKR` (TAG) inserted on `AV-EQUIP`: RACK-01 @ (0,0), SPK-01 @ (12000,8000),
SPK-02 @ (10000,4000).

| Route entity | Geometry | Hand calculation | Expected |
|---|---|---|---|
| LWPOLYLINE | (0,0)→(0,8000)→(12000,8000) | 8000 + 12000 | 20 000 mm = 20.000 m |
| LWPOLYLINE with bulge | (0,0)→(4000,0), bulge 1 to (4000,4000), →(10000,4000) | 4000 + π·2000 + 6000 | 16 283.1853 mm = 16.2832 m |
| LINE (3D) | (0,0,0)→(0,0,6000) | vertical | 6000 mm = 6.000 m |
| SPLINE | 4 fit points | not measured | reported as unsupported, no length |

Bulge b on a span with chord c: θ = 4·atan(|b|), r = c / (2·sin(θ/2)),
arc = r·θ. For b = 1, c = 4000: θ = π, r = 2000, arc = 2000π.

## synthetic-ballroom-r12-no-units.dxf

DXF R12 (AC1009). R12 has no `$INSUNITS`, so real-world units are unknown.
One 2D POLYLINE (0,0)→(0,30)→(40,30): 70 drawing units. Expected: length in
drawing units = 70, length in metres = unresolved, finding `UNITS_UNRESOLVED`
(error).

## synthetic-unitless-r2018.dxf

DXF R2018, `$INSUNITS = 0` (unitless). One LWPOLYLINE (0,0)→(3,4): 5 drawing
units, metres unresolved.

## synthetic-edge-cases-r2018.dxf

SHA-256 `5d78e9eb5374d601467b3dc6205e43a22561fe1326820efa29d4ad64f9637924`.
`$INSUNITS = 4`. Inputs that must **not** become a cable length (from the
independent review in `docs/handoffs/sonnet-spike-review-2026-10-24.md`).

| Entity | Expected |
|---|---|
| 2D POLYLINE (0,0,0)→(3000,0,4000) | 3000 du = 3.000 m. 2D vertex Z is not geometry (5000 would be wrong) |
| Polyface mesh POLYLINE | unsupported, not measured |
| Spline-fit 2D POLYLINE (flag 4) | unsupported, not measured |
| Closed single-vertex LWPOLYLINE | 0 du with `ROUTE_ZERO_LENGTH` warning |
| LWPOLYLINE inside block `ROUTE_BLOCK` (inserted at scale 2) | unsupported (`space: block`), `ROUTE_GEOMETRY_IN_BLOCK` warning |
| LINE in paper space, 100 units | 100 du, metres unresolved, `ROUTE_IN_PAPER_SPACE` warning |
