# ADR-0014: AV OFFICE and I MISS CUE inside StageBay

Status: PROPOSED (awaiting the project owner's confirmation of scope; the recorded scope: "everything").
Date: 2026-12-22. Evidence: `docs/research/av-office-and-i-miss-cue-analysis.md`.

## Context
the project owner's own apps AV OFFICE (documentation: diagram, racks, LED, rigging CAD, gear list,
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
the project owner's call; default is Documentation first, show control second.

## Open
Source ownership of both apps, a sample I MISS CUE show file, Smode edition, rigging scope.

## Scope conflict found in the project owner's later paste (2026-12-22, follow-up scope note)
The prompt he pasted after "everything" says StageBay must NOT be an AV OFFICE clone, has
NO logistics module (no deliveries, case dispatch, shipping), and NO CAD authoring
(CADcraft is the drawing tool; StageBay consumes drawings through a versioned interchange
contract). Until he decides, these matrix rows are HELD, not dropped:
- Rigging CAD: A27 to A31 (slice R). Only the data side (weights as inputs, lens cone
  geometry as calculation) could stay; the drawing editor would go to CADcraft.
- Cases, deliveries, spare case: A33 to A35 (slice D). Equipment requirements stay.

Added from the paste, to be tracked in the matrix: findings model with severity, category,
status and "accepted with documented justification" (never auto-dismiss); cross-module
sync through domain services and events, never UI-to-UI state; reusable assemblies
("ensembles") of equipment configurations; every export labelled with production,
revision, date, language and stale/unapproved status. Claims in the paste come from a
chatbot reading the website and manual and are checked only against the manuals read here.

## Decision on the scope conflict (the project owner, 2026-12-22, card): data only
No rigging drawing editor and no delivery or case-dispatch logistics. Kept: lens cone and
throw calculations, load/weight estimates as calculations on equipment data (with the
engineer-approval notice), per-case equipment requirements as data, spare percentages.
Drawings come from CADcraft through a versioned interchange contract. Status: ACCEPTED for
this scope; ADR otherwise still PROPOSED.
