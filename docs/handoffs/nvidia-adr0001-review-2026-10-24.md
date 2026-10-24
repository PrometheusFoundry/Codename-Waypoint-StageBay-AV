# Handoff: NVIDIA reviewer, ADR-0001 second opinion

- Task ID: DT-006
- Status: VERIFIED (call ran; GIDEON reviewed each finding; see ADR-0001)
- Objective: an independent critique of the CAD ingestion decision from a model family other than Claude
- Model: requested `nvidia/nemotron-3.5-super-vl-120b-a12b`. The API served `private/nvidia/nemotron-3.5-super-120b-a12b`, which is the provider's own substitution.
- Mechanism: GIDEON ran `node ~/.claude/bin/nv.mjs strong <prompt-file>` from a Claude Code session on the Windows PC. Text only. Only the decision summary was sent; no files and no client data.
- Usage: 374 prompt + 2843 completion tokens (2300 reasoning)
- Files changed: none by the model. GIDEON recorded this file, the disposition table in ADR-0001, and DT-006 in the model registry.

## Response (verbatim)

**Verdict:** I agree conditionally. The "never guess" stance is sound, but Phase 1 leans on unproven parsing and deferred unit confirmation, creating traceability risks that must be gated before release.

1. **Critical — Wrong or deferred units.** Unitless/R12 DXFs are accepted and lengths remain unresolved until a person confirms the unit. If confirmation is skipped, bypassed, or mistaken, the app emits an incorrect length.
   *Mitigation:* Make unit attestation a mandatory, immutable gate: no length report is generated until the user explicitly selects and stores the unit alongside the source checksum; route computation must be blocked otherwise.
2. **Critical — Parser correctness.** The MIT `dxf` crate's fidelity for R2000+ ASCII, `$INSUNITS` edge cases, and coordinate precision is unproven. A silent misparse yields a wrong length that looks traceable.
   *Mitigation:* Build a golden-file suite using AutoCAD-exported DXFs with independently verified lengths; run property-based round-trip checks before every release.
3. **High — Incomplete routes on flagged geometry.** Unsupported entities (SPLINE/ARC, blocks, xrefs, OCS/UCS, paper-space) are flagged but not measured. Users may mistake partial route lengths for complete ones.
   *Mitigation:* Fail route calculation if any segment in the selected path is unsupported; export an entity-handle exclusion report so the gap is visible and auditable.
4. **High — Broken traceability chain.** The DWG checksum is optional ("if supplied"). Without it, a length cannot be tied back to the original CAD geometry.
   *Mitigation:* Require a source-file checksum (DWG or DXF) at import and store it immutably with the length record; reject imports lacking it.
5. **Medium — PDF fallback calibration.** Manual calibration on vector/scanned PDFs is not traceable to CAD geometry and risks being conflated with measured lengths.
   *Mitigation:* Segregate PDF-derived lengths in a separate "calibrated" tier with explicit sign-off; never merge into CAD-measured reports without a clear label.
6. **Medium — DWG spike and performance unknowns.** The ACadSharp .NET sidecar adds interop and licensing uncertainty; no large-file performance tests exist.
   *Mitigation:* Define DWG-vs-DXF equivalence tests (handles, coordinates, units) before promoting the spike; add streaming-parse benchmarks and a documented file-size/entity cap.

## GIDEON's integration notes
Findings 1, 2, 3, 5 and 6 are accepted. Finding 4 is partly accepted: the reviewer missed that the DXF checksum is always recorded. Finding 3 adds a new rule for when route assembly is built (Phase 1). The disposition is in ADR-0001.
