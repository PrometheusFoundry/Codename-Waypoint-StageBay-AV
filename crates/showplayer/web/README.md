# StageBay Media Server

The Media Server is StageBay's integrated workspace for cue-driven audio and video playback, output management, and media preparation.

It is hosted by the StageBay desktop application and operates locally. The workspace is designed for live production environments where playback continuity, predictable control, and recovery behaviour matter.

## Capabilities

- Cue-based playback with standby, GO, stop, pause, resume, waits, and sequence behaviour.
- Audio and video playback with multiple output windows.
- Media preparation and conversion through FFmpeg, with source files preserved.
- Output placement and display management.
- OSC and MIDI control where enabled by the operator.
- Audio processing and optional VST3 hosting.
- Show-file save, recovery, and version history.
- Playback/operator separation so ordinary workspace navigation does not interrupt an active show.

## Running inside StageBay

The Media Server is started by the StageBay desktop shell. Its playback surface remains alive while the operator navigates to other StageBay workspaces. Output windows are created and managed by the desktop host.

The browser-only demonstration does not provide the native playback host, hardware access, or full output-window behaviour.

## Data and compatibility

Show data and media remain on the local workstation or production storage selected by the operator. Conversion creates derived files and does not overwrite source media.

The application retains compatibility handling for supported existing show files and settings. Compatibility behaviour is covered by the StageBay integration tests.

## Safety and production use

- Test shows, outputs, and control mappings before using them in a live production.
- Confirm display assignments and audio devices before GO.
- Verify external-control network settings before enabling remote control.
- Keep an independent emergency blackout path available for lighting.
- Run the packaged desktop application for hardware verification; browser tests alone are insufficient.

## Development

The playback engine is hosted by the Rust desktop layer. The web operator interface is located alongside the engine's web assets. StageBay owns the application shell, project integration, show-control and lighting boundaries.

Build and test instructions are maintained in the repository's root development documentation.
