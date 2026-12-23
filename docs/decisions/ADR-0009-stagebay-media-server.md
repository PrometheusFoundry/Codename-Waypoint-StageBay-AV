# ADR-0009: StageBay Media Server integration

- Status: **Accepted for implementation**, subject to the verification gates below.
- Scope: integrate a cue-driven media playback workspace into StageBay while keeping show control, lighting, project data, and application lifecycle under StageBay's control.

## Context

StageBay requires reliable audio and video playback, cue sequencing, multiple output windows, media preparation, external control, and recovery behaviour. These capabilities must operate as part of the StageBay desktop application and remain available offline.

## Decision

Use a dedicated media-engine crate hosted by the StageBay desktop shell. The media workspace communicates with the host through a narrow local interface. StageBay owns the project-level cue model, lighting patch, DMX output, application navigation, and integration lifecycle. The media engine owns playback-specific decoding, rendering, audio processing, and output presentation.

The integration must preserve existing show files and established control behaviour. Compatibility paths are retained only where required to open existing user data; they must not become new public-facing product names or dependencies.

## Architecture boundaries

1. **StageBay domain:** project data, cue identity, show control, lighting patch, validation, and shared DMX transport.
2. **Media engine:** audio/video playback, media preparation, output windows, waveform and preview facilities, and playback-specific processing.
3. **Desktop host:** native dialogs, display enumeration, output-window lifecycle, local IPC, crash recovery, and safe shutdown.
4. **User interface:** the Media Server workspace is presented as a native StageBay area. Internal engine pages remain isolated from the main application process.

## Operational requirements

- A running show must continue through ordinary StageBay page navigation.
- A failed operator interface must not silently leave outputs in an unsafe state.
- Panic and blackout behaviour must be available and tested.
- External control is disabled or restricted by default and must be explicitly configured.
- Media conversion must never overwrite source assets.
- Existing projects and settings must remain recoverable during upgrades.
- The application must work offline after installation.

## Verification gates

Before release, verify on supported Windows and macOS configurations:

- cue start, stop, pause, resume, waits, and sequence modes;
- audio and video output on multiple displays;
- media import, conversion, relinking, and packaging;
- MIDI and OSC behaviour where enabled;
- lighting output and emergency blackout;
- recovery after renderer or host failure;
- opening existing show files and settings;
- installation, upgrade, and clean uninstall.

Real hardware tests must be recorded separately from automated or simulated tests.

## Security and distribution

The media engine is maintained as part of StageBay. Distribution rights, notices, and third-party dependency obligations must be reviewed before shipping binaries. Do not publish private repository URLs, personal account identifiers, local machine paths, credentials, or internal handoff transcripts in this repository.

## Consequences

This hybrid boundary avoids rewriting mature playback capabilities while keeping StageBay's project model and show-control responsibilities coherent. It also creates a clear seam for future engine replacement or additional playback backends.
