# Handoff: claude-code-orchestrator
- Date: 2026-10-24
- Milestone/task: First milestone, discover before building (Phase 0)
- Status: complete for what synthetic material allows; blocked on real samples and user decisions for the rest
- Scope and acceptance criteria:
  1. `docs/repository-inventory.md` ✓
  2. `docs/format-support-matrix.md` ✓
  3. `docs/decisions/ADR-0001-cad-ingestion.md` ✓ (Proposed)
  4. `docs/decisions/ADR-0002-desktop-stack.md` ✓ (Proposed, with unresolved questions)
  5. Offline spike reading a representative drawing and reporting units/geometry with evidence ✓ on **synthetic** DXF only
  6. This handoff ✓
- Files changed: new repository. `README.md`, `CLAUDE.md`, `.gitignore`,
  `docs/` (brief and plan copied verbatim, inventory, matrix, two ADRs, this
  handoff), `scripts/generate_synthetic_dxf.py`, `fixtures/synthetic/dxf/`
  (3 DXF, `EXPECTED.md`, sample JSON report), `spikes/cad-ingest-spike/`.
- Decisions and rationale:
  - CAD input for Phase 1–2 = DXF R2000+ via Rust `dxf` 0.6.2 (MIT), behind an
    adapter. Direct DWG deferred to a separate spike (ACadSharp first) because
    every DWG path has licensing or fidelity risk and no sample exists.
  - ODA File Converter is not usable for venue operations without ODA membership
    (non-commercial only for non-members).
  - Windows 10/11 first, Tauri 2 + React/TS + Rust. Based on the only visible
    device being Windows; not confirmed.
  - Spike measures only LINE/LWPOLYLINE/POLYLINE (with bulge arcs). Everything
    else on the route layer is listed as unsupported, never estimated.
- Checks run and results:
  - `cargo test` in `spikes/cad-ingest-spike`: 5 passed.
  - Same tests plus a CLI report run inside `unshare -rn` (no network; outbound
    `curl` failed to resolve): all passed. This shows the parser needs no network.
  - Dependency licenses via `cargo metadata`: all MIT/Apache-2.0/BSD/Zlib/Unlicense.
- Not run: anything on real drawings; DWG of any kind; PDF parsing/calibration;
  CSV/XLSX import; binary DXF; DXF R13–R2013; large-file performance; Windows
  build of the spike (built on Linux only).
- Known issues / risks:
  - `dxf` crate maps absent/unknown `$INSUNITS` to `Unitless` (safe direction,
    but loses provenance). Production adapter must read raw header pairs.
  - No OCS/UCS/block-transform handling yet; positions are raw insertion points.
  - `dxf` pulls in the `image` crate (thumbnails); acceptable, but heavy.
  - Real files may route cables on many layers, use SPLINEs/ARCs, xrefs, or
    paper-space viewports. Unknown until samples are seen.
- Remaining work (Phase 0):
  - Run the spike against 1–2 authorized real DXF exports, locally, and record
    findings (no files committed).
  - PDF calibration spike (pdfium) on a vector PDF.
  - DWG spike with ACadSharp, comparing against the AutoCAD-exported DXF.
  - User answers to ADR-0001/0002 open questions.
- Next exact action: get one authorized representative drawing (DWG plus its
  AutoCAD DXF export) from the user, run
  `cargo run --release -- <file.dxf> <route-layer>` locally, and update the
  format matrix with what was actually found (units, route layers, entity mix).
  If no sample is available, start Phase 1: `crates/domain` with units, route
  sum, explicit allowances, and stock-length selection, plus golden tests.
- Integration notes for parent/orchestrator: no sub-agents were used; no child
  handoffs to integrate.
