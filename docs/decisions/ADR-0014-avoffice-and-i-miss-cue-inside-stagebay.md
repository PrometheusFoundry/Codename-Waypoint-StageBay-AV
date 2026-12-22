# ADR-0014: AV OFFICE and I MISS CUE inside StageBay

Status: PROPOSED (awaiting Mubeen's confirmation of scope; his reply so far: "everything").
Date: 2026-12-22. Evidence: `docs/research/av-office-and-i-miss-cue-analysis.md`.

## Context
Mubeen's own apps AV OFFICE (documentation: diagram, racks, LED, rigging CAD, gear list,
IP list) and I MISS CUE (cue list controlling Smode, Resolume, Art-Net, OSC) overlap
StageBay's departments. He wants every function of both available in StageBay.

## Decision
1. Both apps become departments of StageBay on the one project database. No embedded
   copies, no second file format as the working store.
2. Every function is tracked in `docs/design/avoffice-imc-parity-matrix-2026-12-22.md`
   with an owner slice and a status. Nothing is claimed beyond demonstrated fixtures.
3. `.avoffice` and I MISS CUE show files are read through adapters into a staged diff
   (raw file kept, nothing silently dropped). Unknown device ids stay as labelled generic
   items.
4. I MISS CUE's server control extends `showctl`; it does not add a third cue list. The
   Cues page stays the one list. Network outputs stay OFF at start and local-network only.
5. Library data (device port maps) is data with a source reference per entry, never code.
   Ports not published by the maker are marked "to be confirmed", as AV OFFICE does.
6. Rigging weights are deterministic, traceable estimates with an engineer-approval
   notice, and are a separate slice after the safety wording is approved.
7. No client data, demo files or binaries in git (public repo).

## Consequences
Large scope, split into independent slices (parity matrix, column "Slice"). Order is
Mubeen's call; default is Documentation first, show control second.

## Open
Source ownership of both apps, a sample I MISS CUE show file, Smode edition, rigging scope.
