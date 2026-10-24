# ADR-0001: CAD ingestion strategy

- Status: **Proposed** (needs user confirmation on the questions at the end)
- Date: 2026-10-24
- Deciders: Mubeen (product owner), Claude Code (proposal)

## Context

Users hold DWG and PDF drawings; DWGs carry structured layers, blocks,
attributes, and positions. The app must run offline, be distributable inside
TKNL, and never produce a length without traceable geometry and confirmed units.
No real DWG/DXF samples were available for this milestone.

## Options

| Option | Offline | Licensing / distribution | Effort | Risk |
|---|---|---|---|---|
| A. Direct DWG via ODA Drawings SDK or Autodesk RealDWG | Yes | Paid membership / license; terms govern redistribution | High (C++ / native interop) | Cost, vendor lock-in, procurement time |
| B. Direct DWG via GNU LibreDWG (sidecar process) | Yes | **GPLv3+**. Shipping it with a proprietary app needs legal review | Medium | License, incomplete entity coverage |
| C. Direct DWG via ACadSharp (.NET sidecar) | Yes | MIT (verified); DWG read AC1014–AC1032 per README | Medium | Unverified fidelity on real venue files; adds .NET runtime |
| D. **DXF as the supported CAD input**, produced by the user from AutoCAD (or another licensed tool they already own); DWG adapter stays behind an interface | Yes | Parser is MIT (`dxf` crate); conversion uses the user's own licensed tool | Low | Extra user step; DXF export settings vary |
| E. ODA File Converter bundled or scripted | Yes | Non-members: **non-commercial use only**. Not usable for TKNL without membership | Low | License |
| F. PDF only + calibration | Yes | Permissive | Medium | Loses blocks/attributes/handles; manual work |

## Decision (proposed)

1. **Phase 1–2 support DXF (R2000+ ASCII) as the CAD input**, read in Rust with
   the `dxf` crate behind an `ImportAdapter` boundary. Users export DXF from
   AutoCAD ("Save As → DXF"). The import manifest records the original DWG's
   checksum if supplied, the DXF checksum, DXF version, and parser version.
2. **R12 and unitless DXFs are accepted for geometry but lengths stay
   unresolved** until a person confirms the unit (recorded as a review change).
3. **Vector/scanned PDF with calibration is the manual fallback** for drawings
   that only exist as PDF.
4. **Direct DWG is a follow-up spike, not a commitment.** First candidate:
   ACadSharp (permissive license, reads DWG and DXF) as an isolated sidecar,
   compared field-by-field against the AutoCAD-exported DXF of the same
   drawing. ODA/RealDWG only if TKNL is willing to license. LibreDWG only after
   legal review of GPLv3 distribution.
5. The production adapter reads raw header code pairs for `$INSUNITS`
   (distinguishing *absent* from *0* and from unknown codes), because the crate
   collapses all three into `Unitless`.

## Evidence

- `spikes/cad-ingest-spike`: 5 golden tests pass offline (network namespace
  with no network). R2018 mm drawing: 20.000 m, 16.2832 m (with bulge arc),
  6.000 m, matching hand calculation; equipment tags RACK-01, SPK-01, SPK-02
  read from block attributes with handles; SPLINE reported, not measured.
  R12 and unitless drawings: geometry read, metres unresolved with an error.
- Not demonstrated: any real drawing, any DWG, binary DXF, R13–R2013 DXF,
  block/OCS transforms, xrefs, large-file performance.

- Independent review (Sonnet worker) found three ways the first spike could
  report a non-path length (polyface meshes, spline-fit polylines, 2D vertex Z)
  plus silent omission of route geometry inside blocks. All fixed and covered by
  `synthetic-edge-cases-r2018.dxf`; 7 tests pass offline.

## Consequences

- Users need one extra step (DWG → DXF) until a DWG adapter is proven.
- DXF export options (version, xref binding, layer state) must be documented in
  an operator guide so every TD produces comparable files.
- Route layer naming must be mapped per project; the spike flags a missing route
  layer instead of guessing.

## Open questions for the user

1. Which AutoCAD (or other CAD) versions do TDs use, and can they export DXF?
2. Is TKNL willing to license ODA or RealDWG if direct DWG proves necessary?
3. Can you share one or two authorized, representative DWG/DXF files (kept out
   of git) to run the spike against?
