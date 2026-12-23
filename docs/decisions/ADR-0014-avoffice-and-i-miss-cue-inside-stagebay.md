# ADR-0014: AV OFFICE and I MISS CUE capabilities inside StageBay

Status: PROPOSED. Scope is governed by the accepted product requirements and parity matrix.
Date: 2026-12-22.
Evidence: `docs/research/av-office-and-i-miss-cue-analysis.md`.

## Context

AV OFFICE and I MISS CUE are reference products whose documented capabilities overlap StageBay departments, including AV documentation, diagrams, racks, LED systems, equipment lists, IP lists and cue-based control of external systems.

The objective is to evaluate useful workflows and capabilities, not to reproduce another product's branding, implementation or proprietary assets.

## Decision

1. Capabilities are implemented as native StageBay departments on the shared project database where they fit the product scope.
2. Every capability is tracked in `docs/design/avoffice-imc-parity-matrix-2026-12-22.md` with an implementation slice and evidence-based status.
3. External project files are read through explicit adapters into a staged diff. Raw input is retained and unknown device identifiers remain visible as generic items.
4. External server control extends the existing `showctl` model. The Cues page remains the single cue list. Network outputs are OFF at startup and local-network only by default.
5. Device-library data includes a source reference per entry. Unpublished port information is marked for confirmation.
6. Rigging weights are traceable estimates with an engineer-approval notice. They are separate from drawing-authoring functionality.
7. No client data, private demo files or unlicensed third-party binaries are committed to this public repository.

## Scope boundaries

StageBay is not an AV OFFICE clone. It does not include logistics dispatch, delivery management or CAD authoring. Drawings are authored in CAD tools and consumed through a versioned interchange contract. Retained capabilities include lens-cone and throw calculations, equipment weight estimates with appropriate approval notices, per-case equipment requirements as data, and spare percentages.

## Consequences

Work is divided into independently reviewable slices. Documentation and parity tracking must distinguish planned, implemented, tested and verified capabilities. No capability is described as complete without reproducible evidence.
