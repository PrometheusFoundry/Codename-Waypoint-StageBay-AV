# Handoff: sonnet-implementer, DXF spike correctness review
- Owner: sonnet-implementer (claude-sonnet-5-5), reporting to Opus orchestrator
- Date: 2026-10-24
- Milestone/task: Phase 0 CAD ingest spike, independent correctness review (read-only)
- Status: complete. Review only; no repo files changed except this handoff.

## Scope and acceptance criteria
Review spikes/cad-ingest-spike/src/lib.rs and tests/golden.rs vs fixtures/synthetic/dxf/EXPECTED.md for bulge math,
closed polylines, 2D vs 3D POLYLINE, LWPOLYLINE OCS, unit mapping, $INSUNITS gating, INSERT attributes, and any length
produced without evidence. Each finding needs file:line and a failing input, verified by running code.

## Files changed
Only this file. Scratch (not in repo): /tmp/claude-0/sonnet-scratch/{gen.py,dxf/*.dxf,cad-ingest-spike/tests/scratch.rs}

## Findings (severity order; all reproduced in scratch with hand-written ASCII DXF, AC1015, $INSUNITS=4)
1. HIGH lib.rs:247-252. POLYLINE measured with no check of polyface flag (64) or spline-fit flags. Only
   is_3d_polygon_mesh is excluded. Input: POLYLINE flags=64 with 4 vertices -> reported as measured "POLYLINE"
   32.41 du / 0.0324 m (mesh vertices/face indices summed as a path). Fix: skip is_polyface_mesh with unsupported finding.
2. HIGH lib.rs:247-252. Curve-fit/spline-fit 2D POLYLINE (flags 2/4, vertex flag 16 = spline frame control points)
   counts control vertices as path. Input: flags=4, vertices (0,0),(10,0)f16,(10,10)f16,(10,5) -> 25 du; the real
   curve length is not 25. Fix: unsupported (or measure only non-frame vertices and flag as approximation).
3. HIGH lib.rs:250. 2D POLYLINE uses vertex Z. DXF 2D vertex Z is not geometry (elevation is on the header).
   Input: 2D POLYLINE (0,0,0)->(3,0,4) -> 5 du, correct 2D length is 3. Need to distinguish is_3d_polyline
   (flag 8) from 2D and zero/ignore Z for 2D; also span_length mixes Z into a bulge chord (line 120-126).
4. MEDIUM lib.rs:210. Only drawing.entities() top level is walked. A route LWPOLYLINE inside a BLOCK definition
   (INSERTed on layer X, scale 2) yields route_geometry empty and NO finding or unsupported entry (blockroute.dxf).
   Silent omission of cable path, and INSERT scale is read but unused. Add a finding when INSERTs reference blocks
   containing route-layer geometry, or report nested content as unsupported.
5. MEDIUM lib.rs:212. Handle is fabricated for handle-less files. R12 LINE with no group 5 -> source handle "3"
   (crate-assigned). SourceRef must be evidence; mark handle as absent/assigned. Same for all five measured items in
   the R12 fixture; golden.rs:50 only checks non-empty on the R2018 file.
6. MEDIUM lib.rs:119-127. Non-finite/huge bulge unguarded. bulge=NaN -> length NaN (not flagged); bulge=1e9 chord 4
   -> 6.28e9 du; inf -> 1e17. Reject non-finite, flag |bulge| beyond a sane bound (theta->2pi makes sin->0).
   Verified fine: sign irrelevant (b=-1 -> 6.283 for chord 4), zero chord -> 0 "line" (arc undefined, but a closed
   1-vertex LWPOLYLINE with bulge returns 0 m with no warning, lw_misc h=5), 1e-12 bulge ~ line, b=1 and tan(pi/8)
   correct. Closed 2-vertex with bulge doubles back (4000 line + 2000pi arc = 10 283 du) which is correct math.
7. LOW lib.rs:244. LWPOLYLINE: elevation (38) and extrusion (210) ignored. Length is invariant under OCS->WCS for a
   single planar entity (verified: elev 7, extrusion (0,0,-1) -> 5 du), so lengths OK; but Z is hardcoded 0 and not
   exposed, so the report cannot support any vertical-run or intersection logic later. Document, do not claim 3D.
8. LOW lib.rs:174-194. Gating is conservative and correct for lengths: R14 file with $INSUNITS=4 -> unresolved
   (ignored by design). R2000+ file with no $INSUNITS -> insunits_raw Some(0) "Unitless" (crate default); the report
   cannot distinguish absent from explicit 0. Raw value should be None when the header var is absent (unverifiable here
   beyond the default; the crate does not expose presence).
9. LOW lib.rs:103-116. Unit factors checked: mm/cm/dm/m/in/ft/yd exact; US survey ft=21 0.3048006, in=22 correct;
   Yard=23? Crate enum has USSurveyYard/Mile -> None (unresolved, safe). Miles(3), microinches -> None (safe).
10. LOW lib.rs:212-214. Paper-space route geometry is listed with a space tag but gets length_m as if model units.
11. TEST GAPS golden.rs: no test for bulge sign direction on real fixture, closed polylines, 2D Z, polyface/spline-fit,
    block-nested routes, NaN bulge, attribute-less INSERT, R13/R14 with $INSUNITS present. Block attributes verified
    working (ATTRIB after INSERT -> TAG/V1; scale [2,2,2] reported, not applied).

## Decisions and rationale
No architecture or ADR changes. Findings 1-3 are length-without-evidence defects against CLAUDE.md "never invent a length".

## Checks run and results
- cargo test --offline in spike dir: 5 passed, 0 failed.
- Scratch test (copy under /tmp/claude-0/sonnet-scratch): all findings above reproduced; output in session only.
- Not run: ezdxf not installed, so no AutoCAD-authored real files; fixtures hand-written. No clippy, no real R13 file.

## Known issues / risks
Spike passes its own golden tests while findings 1-5 remain; green tests are not evidence of correctness beyond fixtures.

## Remaining work
Fix 1-6 in lib.rs and add fixtures plus hand-calculated rows to EXPECTED.md for each failing input (orchestrator decides).

## Next exact action
Assign implementer to add `is_polyface_mesh`/spline-fit/2D-Z handling and the nested-INSERT finding, with fixtures
for the inputs above, then rerun cargo test --offline.

## Integration notes for parent/orchestrator
Do not mark the spike's DXF measurement as accepted for POLYLINE until 1-3 are fixed. LINE and LWPOLYLINE with
finite bulge are verified correct on tested inputs.
