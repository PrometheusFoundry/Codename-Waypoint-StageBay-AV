# StageBay integration research

Date: 2026-12-23. Status: research reference; recommendations are not implementation guarantees.

## Scope and method

This folder records technical and licensing research used to evaluate interoperability with external AV tools. Each source note describes what was inspected and what remains unverified. Research notes are not endorsements, redistributable source code, or proof of compatibility.

## Integration principles

- Keep StageBay's runtime local and usable without cloud services.
- Prefer documented file interchange and supported protocols for external applications.
- Preserve existing StageBay project data and workflows when adding adapters.
- Keep GPL and AGPL applications external unless a separate legal review approves another approach.
- Record provenance and licence notices for code and assets actually incorporated into the repository.
- Do not commit client data, private demo files, credentials, or third-party binaries without an explicit distribution review.
- Treat all untested platform, hardware and network behaviour as unverified.

## Existing StageBay capabilities

StageBay includes cable takeoff, drawing viewing, pull-sheet reconciliation, equipment and stock records, project archives, labels, signal flow, timing, cue control, lighting data and a media playback workspace. Capability status is defined by the relevant implementation, tests and release notes, not by research comparisons.

## Research status

The companion notes in this folder summarize selected external repositories and products. Their contents should be revisited when upstream versions or licences change. No runtime dependency on an external project should be inferred unless it is declared in StageBay's manifests and documented in the relevant architecture decision.

## Review gate

Before an integration is shipped, verify licence compatibility, attribution requirements, source provenance, dependency security, offline behaviour, data handling, and platform-specific tests. Keep all findings reproducible and avoid embedding personal or employer-specific context in public project documentation.
