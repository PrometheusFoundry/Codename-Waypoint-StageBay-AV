# AutoCAD (Autodesk): software audit

Date: 2026-12-20. Owner: GIDEON (assembly thread). Status: PROPOSED. Role: engineering-canvas reference (spec 21.1 item 9) and the **origin of TKNL drawings**. StageBay never needs AutoCAD at runtime. Feature rows: `../feature-matrix/autocad.csv`.

Evidence: **Documentation verified** from Autodesk's public DXF Reference index (2018 edition) and the "Glossary of AutoCAD Terms" help page. **Source-code verified** only for StageBay's own reader (`crates/cad`). **Hands-on tested: none** (no AutoCAD in the research container). Interface and command behaviour beyond the glossary are **Not yet verified**.

## A. Interface

Documented by the glossary only: model space and paper space with layout viewports, object snaps and object snap tracking (temporary tracking points), user and world coordinate systems, tool palettes and DesignCenter entries, annotative scale. Toolbars, ribbon, command line, shortcuts, selection rules and multi-monitor behaviour were not read. StageBay should not claim to match them.

## B. Functional workflows (spec 26.6 sequence)

The spec's AutoCAD sequence is: import drawing, configure layers, select objects, measure, annotate, export. Reconstruction against what StageBay already does:

| Step | AutoCAD concept (source) | StageBay today |
|---|---|---|
| Import drawing | DWG native; DXF exchange [1] | DXF read, DWG spike via acadrust (`crates/cad`, ADR-0001, ADR-0008) |
| Layers | LAYER symbol table [1] | Layers read; filtering behaviour per fixtures only |
| Select objects | Not read | Click-to-trace; no AutoCAD-style crossing/window selection documented |
| Measure | Not read in detail | Integer micrometre engine (`crates/domain/src/measure.rs`) |
| Annotate | Annotative objects and scales [2] | Annotated DXF export (per handoff, not re-checked) |
| Export | DXF reference [1] | CSV, XLSX, PDF, annotated DXF |

## C. Technical architecture

DWG is Autodesk's proprietary binary format; its internals are not public and were not investigated. DXF is documented: sections HEADER, CLASSES, TABLES (APPID, BLOCK_RECORD, DIMSTYLE, LAYER, LTYPE, STYLE, UCS, VIEW, VPORT), BLOCKS, ENTITIES, OBJECTS, THUMBNAILIMAGE, with group codes in numerical order [1].

## D. Algorithms

Observable and documented: arcs from polyline bulges (StageBay implements `c·θ/(2·sin(θ/2))`, θ = 4·atan(bulge), in `crates/cad/src/lib.rs`, source-code verified; independent recomputation by a second implementation still to do). Block transforms, OCS and nested inserts are documented in the DXF reference but are not applied by StageBay yet (ADR-0001 lists them as gaps).

## E. File formats

- DXF: public reference; StageBay reads it with the MIT-licensed `dxf` crate.
- DWG: closed. Options already weighed in ADR-0001 and ADR-0008 (ODA, RealDWG, ACadSharp, LibreDWG GPL rejected, acadrust MPL-2.0 spike). A DWG saved by real AutoCAD has **not** been tested; that needs an authorised sample (existing blocker B1).
- Sheet set data is XML [2]; not used.
- Never assume DWG and DXF carry identical data.

## F. Licensing and limits

AutoCAD code and DWG internals are not reused. Autodesk's DXF Reference is public documentation. ODA and RealDWG terms (ADR-0001) govern any native DWG route. No Autodesk assets copied.

## G. What AutoCAD does poorly for cable takeoff (PROPOSED analysis)

- No built-in notion of a cable run's explainable length (measured path, slack rule, source drawing, units confirmation); StageBay records these per result.
- Units depend on the header; an absent or zero value silently becomes unitless, which StageBay treats as unresolved rather than guessing.

## H. Integration assessment

DXF **File exchange**, already built. DWG **File exchange** via sidecar adapter, spike only. LISP, .NET and COM automation: **Reference only**, not read; no runtime dependency.

## I. Evidence ledger and gaps

Documentation verified: DXF section and entity list, glossary concepts. Not yet verified: command behaviour, data extraction, xref attach rules, DWG versions StageBay can read from a real AutoCAD file. Next step: an authorised, sanitised DWG from TKNL.

## Sources

1. Autodesk DXF Reference (2018) index, https://help.autodesk.com/cloudhelp/2018/ENU/AutoCAD-DXF/files/index.htm.
2. Glossary of AutoCAD Terms, https://help.autodesk.com/cloudhelp/2018/ENU/AutoCAD-LT/files/GUID-C4325DCB-3648-4463-8135-629EA7F72AB0.htm.
3. StageBay: `docs/decisions/ADR-0001-cad-ingestion.md`, `ADR-0008-dwg-import-spike.md`, `docs/format-support-matrix.md`, `crates/cad/src/lib.rs`.
