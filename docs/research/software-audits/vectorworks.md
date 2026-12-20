# Vectorworks Spotlight and Vision: software audit

Date: 2026-12-20. Owner: GIDEON (assembly thread). Status: PROPOSED. Role: AV production-design reference for Venue and System Design (spec 21.1 item 10). Feature rows: `../feature-matrix/vectorworks.csv`.

Evidence: **Documentation verified** from Vectorworks' public Spotlight and Vision product pages, and from the public MVR 1.6 and GDTF specification text on GitHub (`mvrdevelopment/spec`). **Hands-on tested: none.** Application internals and the `.vwx` format: **Not yet verified**.

## A. Interface

Not documented on the pages read. The product pages describe capabilities (2D and 3D design, worksheets, markup) but not panels, tool sets or shortcuts. Interface rows are therefore absent. Nothing is claimed about Vectorworks' UI.

## B. Functional workflows (as the pages describe them)

1. Sketch and model a stage in 2D and 3D; place instruments and trusses from a library [1].
2. Patch the show and export fixture data using GDTF and MVR [1].
3. Visualize live in Showcase, or send the model to Vision, a free stand-alone previz app for Mac and PC that connects to a lighting console [1][2].
4. Generate build drawings, light plots, inventories and seating counts as documents that update with design changes [1].
5. Share the project with teammates through Project Sharing and cloud services [1].

## C. Technical architecture

Proprietary application; internals not public. Public interchange standards are fully documented and are the useful part:

- **GDTF** (DIN SPEC 15800): a device type described as a ZIP with an XML description (geometry, DMX modes, attributes) [3].
- **MVR** (DIN SPEC 15801): a scene exchange ZIP with one root file `GeneralSceneDescription.xml`, building on GDTF. The spec's typical flow: A saves, B imports, B changes parameters and saves, A imports and applies the changes [3].

## D. Algorithms

Not public. Spatial measurements, rigging load (Braceworks, product link seen only) and seating counts are Not yet verified. StageBay would implement its own tested calculations.

## E. File formats

- `.vwx`: not inspected. No import or export is claimed.
- MVR and GDTF: open, documented. Strongest interoperability candidate for the equipment catalogue and rig exchange. Compatibility with real Vectorworks exports is **Not yet verified**; test only with the user's own exports.

## F. Licensing and limits

Vectorworks is commercial; Vision is free per its page [2]. MVR and GDTF are DIN SPECs; the repository licence file was not found at the expected path (404), so reuse terms of spec text and sample files are **Not yet verified**. StageBay should implement the formats from the specification and credit it, not copy text.

## G. What it does poorly for StageBay's goals (PROPOSED analysis)

- No cable-length takeoff from a measured plan in the pages read; StageBay's strength.
- Cloud sharing conflicts with offline-first.

## H. Integration assessment

**File exchange** through MVR/GDTF (Not Started). No runtime integration. Vision: **Reference only**.

## I. Evidence ledger and gaps

Verified: Spotlight capability list, Vision description, MVR and GDTF structure. Gaps: Vectorworks help (host not on the allowlist), `.vwx`, shortcuts and UI. Next step: read the MVR spec fully and write an ADR before any import code.

## Sources

1. Vectorworks Spotlight page, https://www.vectorworks.net/en-US/spotlight.
2. Vectorworks Vision page, https://www.vectorworks.net/en-US/vision.
3. MVR 1.6 (DIN SPEC 15801) and GDTF (DIN SPEC 15800), https://github.com/mvrdevelopment/spec (files `mvr-spec.md`, `gdtf-spec.md`).
