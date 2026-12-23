# ADR-0009: Integrated Media Server

- Status: Superseded by ADR-0015.
- Date: 2026-12-20; revised 2026-12-23.

## Context

StageBay requires cue-based playback for audio, video, still images and text, with multiple display outputs, show-file persistence, media relinking, OSC control, lighting integration and recovery from operator-interface failures.

The media workspace must operate locally, remain usable without cloud services, and integrate with StageBay's project data and show-control model. Existing show files and external control workflows must remain compatible where practical.

## Decision

StageBay provides an integrated media engine hosted by its Rust desktop layer. The engine runs in an isolated playback page while the desktop shell owns filesystem access, dialogs, output windows, OSC transport, lighting integration and lifecycle management.

The implementation is maintained as StageBay code. Its public interface is the StageBay media workspace and documented StageBay show formats. Internal implementation details are not a substitute for the supported application interface.

## Requirements

1. Preserve cue-based playback, audio/video outputs, image and text cues, timers, transitions and operator controls.
2. Keep media processing local and make network outputs opt-in, with local-network restrictions by default.
3. Keep playback isolated from the operator interface so a UI failure does not unnecessarily interrupt an active show.
4. Preserve show-file compatibility and provide explicit migration behaviour when formats change.
5. Keep media originals unmodified; relinking and packaging must be explicit operator actions.
6. Document platform-specific verification separately. A passing Linux test does not imply Windows or macOS validation.
7. Keep third-party dependencies and their licences documented; do not infer redistribution rights from technical access to source code.

## Consequences

The Media Server workspace remains a first-class StageBay department. The playback engine, cue model, project data and lighting services must be tested together. Feature coverage and platform verification belong in StageBay-owned test fixtures and release notes.

## Verification status

Platform-specific playback, output routing, audio devices, MIDI, plug-ins, real projectors and lighting hardware require explicit testing on each supported platform. Unverified items must remain labelled as such.
