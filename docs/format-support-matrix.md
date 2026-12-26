# Format support matrix

- Date: 2026-10-24
- Status legend: **Demonstrated** (synthetic fixture + automated test, offline),
  **Candidate** (researched, not run), **Manual fallback**, **Unknown**.
- No real files were available. Nothing below is demonstrated against real
  venue drawings.

## Drawings

| Format / version | What we need from it | Local option | License / distribution | Status | Known limitations | Manual fallback |
|---|---|---|---|---|---|---|
| DXF R2000–R2018 (AC1015–AC1032), ASCII | `$INSUNITS`, layers, INSERT + ATTRIB, LINE/LWPOLYLINE/POLYLINE geometry, handles | Rust `dxf` 0.6.2 | MIT, pure Rust, no network | **Demonstrated** on R2018 (`synthetic-ballroom-mm-r2018.dxf`) | Crate maps missing *or unknown* `$INSUNITS` to Unitless (safe, but the adapter should read raw header pairs for provenance). No OCS/block transform helpers. Pulls in `image` crate for thumbnails | User confirms unit; manual route trace |
| DXF R12 (AC1009) | same, minus units | Rust `dxf` 0.6.2 | MIT | **Demonstrated** (`synthetic-ballroom-r12-no-units.dxf`): geometry read, units correctly reported unresolved | No `$INSUNITS` in R12. Real-world unit must be confirmed by a person | User selects unit; length stays unresolved until then |
| DXF R13/R14, R2000–R2013 specifically | same | Rust `dxf` 0.6.2 | MIT | **Candidate** (parser claims support; only R12 and R2018 tested) | | |
| Binary DXF | same | Rust `dxf` 0.6.2 (claims binary support) | MIT | **Unknown** | | Re-export as ASCII DXF |
| DXF entities: SPLINE, ARC, CIRCLE, ELLIPSE, MLINE, HATCH, polyface/mesh POLYLINE, curve- or spline-fit POLYLINE | route geometry | — | — | **Not measured**: reported by handle as `ROUTE_ENTITY_UNSUPPORTED` (SPLINE, polyface, spline-fit tested) | ARC is simple to add. SPLINE needs an explicit, documented approximation decision or must stay unsupported | Redraw route as polyline in the review UI |
| Block internals, nested blocks, xrefs, paper-space viewports, UCS/OCS | positions in a single project coordinate system | — | — | **Not transformed** in spike. Route geometry inside blocks and in paper space is detected and flagged, never converted to metres (tested) | Insertion points are read raw; transforms are Phase 2 work | |
| **DWG** (any version) | same as DXF | ODA File Converter (DWG→DXF) | Free download, but **non-members may use it for non-commercial purposes only** ([ODA](https://www.opendesign.com/node/3218)). Commercial or bundled use needs ODA membership | **Candidate**, not run | Separate install; licensing blocks bundling without membership | User exports DXF from AutoCAD |
| DWG | | ODA Drawings SDK | Paid ODA membership | **Candidate** | Cost, C++ integration | |
| DWG | | Autodesk RealDWG | Autodesk license, Windows/macOS | **Candidate** | Cost, license terms | |
| DWG | | GNU LibreDWG 0.13.x (`dwgread`, `dwg2dxf`) | **GPLv3+**. Bundling a GPL binary with a proprietary app needs legal review even as a separate process ([GNU manual](https://www.gnu.org/software/libredwg/manual/html_node/Overview.html)) | **Candidate** | Reads r1.2–r2018 (~99% claimed); some entities incomplete; DXF output sometimes rejected by AutoCAD | |
| DWG | | ACadSharp (.NET) | **MIT** ([LICENSE](https://raw.githubusercontent.com/DomCR/ACadSharp/master/LICENSE)) | **Candidate**. README lists DWG read for AC1014–AC1032 (R14–2018+) and DXF read AC1009–AC1032, ASCII and binary ([README](https://github.com/DomCR/ACadSharp)). Targets net8–10, netstandard2.0/2.1, net48 | Entity coverage, $INSUNITS access, and network behaviour not yet verified from source. Single maintainer. .NET sidecar process | |
| PDF, vector | paths + text, scale | `pdfium` via `pdfium-render` (BSD/Apache) or `lopdf` (MIT) | Permissive | **Candidate** | PDF is never to scale until calibrated against a known dimension; show residual | Calibration + manual trace |
| PDF, scanned/raster | image only | local render (pdfium) | Permissive | **Candidate** | No geometry; manual only | Calibration + manual trace |

## Pull sheets and cable lists

| Format | Local option | License | Status | Notes | Manual fallback |
|---|---|---|---|---|---|
| CSV | Rust `csv` | MIT/Unlicense | **Candidate** | Encoding (UTF-8 vs Windows-1252) and delimiter must be detected and shown | Column mapping preview |
| XLSX / XLSM / XLS / ODS | Rust `calamine` =0.38.0 (read; ADR-0005) | MIT | **Demonstrated** on synthetic fixtures only (`crates/pullsheet/tests/fixtures/synthetic-pull.*`, saved by LibreOffice) | One worksheet (operator can pick); formulas read as saved, never evaluated; dates and error cells kept as written and flagged with the cell ref. A title above the header is skipped (header line detected or chosen, stage 9d; tested on CSV and in unit tests). Merged cells NOT tested. XLSB accepted but NOT tested | Save as CSV; column mapping preview |
| PDF pull sheet (text) | `pdf-extract` =0.12.1 (MIT, on `lopdf`), ADR-0006 | Permissive | **Experimental** (synthetic fixtures only; no real client PDF tested yet) | Rows rebuilt from character positions, always through the staged review; footers, repeated headers, pages cut in width and scans reported; passwords refused | Excel/CSV version or manual entry; wrapped cells fixed by manual edit |
| Equipment pull sheet (PDF text, XLSX, CSV) dropped on a project (ADR-0016) | `crates/intake` over the readers above | MIT | **Demonstrated** on synthetic fixtures only (`crates/intake/tests/fixtures/`) | Quantity and name columns, or `2 x Name` lines; kinds and library models recognised by rules, shown for review. No real rental sheet tested yet | Choose the header and columns on the page, or add the device by hand |
| PDF pull sheet (scan) | none (OCR out of scope for v1) | — | **Manual fallback** | Refused with "PDF sans texte (scan ?)" | Manual entry |

## Exports (for later phases)

| Format | Candidate | License | Status |
|---|---|---|---|
| CSV | Rust `csv` | MIT/Unlicense | Candidate |
| XLSX | `rust_xlsxwriter` | MIT/Apache-2.0 | Candidate |
| PDF | `printpdf` or `typst` (embedded) | MIT / Apache-2.0 | Candidate |

## Evidence of local-only operation

The spike's tests and a full report run were executed inside a network
namespace with no network (`unshare -rn`; `curl` to a public host failed to
resolve), and all passed. Parsing reads only the given file.
