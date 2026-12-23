# StageBay Media Server

The Media Server provides cue-based playback for video, audio, still images and text, with multiple display outputs and external show-control integration.

## Start and operate

Open the **Media Server** workspace from the StageBay desktop application. Use the cue list to organise media and show-control actions. The standby marker identifies the next cue; **GO** fires it. Use the operator controls for pause, stop and panic actions.

## Shows and media

StageBay show files store cue configuration and media references. Media is referenced by path and may be collected alongside a show when preparing a portable production folder. Missing media is reported to the operator and must be relinked explicitly. Original media files are not modified by playback.

## Outputs

Video outputs can be opened on available displays in windowed or fullscreen mode. Output routing and display behaviour depend on the host operating system and available hardware. Verify the target machine, displays and audio devices before a production.

## Control and integration

The media engine supports local show-control integration, including OSC and lighting workflows configured by the operator. Network outputs are subject to StageBay's local-network and opt-in safety rules. Confirm ports and feedback destinations before connecting external control systems.

## Media tools

Supported media formats depend on the installed decoding and conversion tools. When conversion is required, StageBay works on derived media and leaves the source file intact. Optional helper tools are discovered at runtime and are not assumed to be bundled with every installation.

## Audio and plug-ins

Audio routing, effects and optional plug-in hosting depend on the installed audio devices and helper components. Test the complete signal path on the production machine. A successful software test does not establish compatibility with every device or plug-in.

## Recovery and verification

The operator interface and playback runtime are isolated so a failure in one does not automatically imply failure in the other. Recovery behaviour, output capture, MIDI, plug-ins, real projectors and lighting hardware require platform-specific validation.

Consult the StageBay release notes and verification records for the capabilities tested in a given release. Do not treat planned or partially verified functionality as production-certified.
