# ADR-0008: DWG import through acadrust (spike)

Status: PROPOSED. Mubeen approved the spike (2026-12-19); the decision to ship it needs a real DWG saved by AutoCAD.

## Context
ADR-0001 chose DXF exported from AutoCAD. Mubeen wants to import a DWG directly into the cable section.

## Options (documentation only, not all tried)
- **acadrust 0.6.9** (MPL-2.0, pure Rust, native DWG read/write R12 to 2018+; reader code ported from ACadSharp, MIT, notice in its THIRD_PARTY_NOTICES.md). Pre-1.0, breaking changes between releases (pinned `=0.6.9`).
- **ODA File Converter**: free separate download; bundling terms NOT confirmed. Would be a second install.
- **LibreDWG**: GPL, rejected (it would make the app GPL).
- **ODA SDK**: paid.

## Decision (spike)
`cablepath_cad::dwg::dwg_to_dxf` reads a DWG with acadrust and re-writes DXF bytes; the existing dxf-0.6.2 parser then reads them, so measuring, units and `Plan::unsupported` behave exactly as for a DXF. The stored original stays the DWG (Copy policy). Annotation export converts the original first and writes a DXF. Nothing is guessed: an unreadable DWG is an error.

## Evidence
Synthetic only. The DWG is written by acadrust from the synthetic venue DXF, so this proves the adapter and the re-parse (same paths, equipment, units and traced length as the DXF), NOT that acadrust reads DWGs saved by AutoCAD. NOT RUN: any real DWG, any DWG from an older AutoCAD, xrefs, blocks with transforms.

## Consequences
- 9 new transitive crates (acadrust, memmap2, minimal-lexical, nom 7, oem_cp, phf 0.11, ryu, whichever, whichever-macros), all permissive (MIT/Apache) apart from acadrust (MPL-2.0, file-level copyleft, we do not modify it). Builds for wasm32 (checked: UI crate clippy).
- Shipping needs the acadrust/ACadSharp MIT notice in the installer's third-party notices (follow-up).
- Dropped on the way: whatever acadrust cannot read or the DXF writer cannot express; `DwgConversion.entities` lists what was read, `Plan.unsupported` lists what is drawn but not measured.
