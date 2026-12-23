# Handoff: StageBay Media Server integration (2026-12-22)

## Purpose

This handoff records implementation and verification notes for the Media Server workspace integrated into StageBay. It is an engineering record, not a user guide or a statement that every platform and hardware combination is release-ready.

## Architecture

- The StageBay desktop shell hosts a dedicated media-engine workspace.
- The Media Server page provides the operator surface.
- A persistent playback surface is retained while StageBay navigation changes, so ordinary page rebuilds do not interrupt an active show.
- Output windows are managed by the desktop host.
- StageBay's lighting patch and shared DMX transport are the authoritative lighting path.
- The integration uses local application interfaces and does not require a cloud service at runtime.

## Behaviour to preserve

- Playback continues while navigating between StageBay pages.
- The operator surface can recover independently from the playback process.
- Output windows remain available on supported displays.
- Panic and blackout behaviour remains accessible.
- Existing show data and settings continue to open.
- Media conversion writes new output files and never modifies originals.

## Verification status

Automated browser and host tests cover selected integration paths. A passing browser test is not a substitute for testing the real desktop application. Windows and macOS behaviour, real displays, audio devices, MIDI devices, lighting interfaces, and network control must be verified on their respective targets before release.

## Known engineering cautions

- Do not assume two separate applications can bind the same external-control port simultaneously.
- Keep one authoritative StageBay lighting patch and DMX sender.
- Validate output-window lifecycle and focus behaviour in a real desktop session.
- Test the Media Server page after changes to its persistent slot or host integration.
- Keep compatibility handling for existing user data explicit and covered by tests.

## Next steps

1. Run the complete workspace test suite.
2. Exercise the Media Server in a packaged desktop build.
3. Verify recovery and shutdown behaviour.
4. Record Windows and macOS hardware-test results.
5. Review dependency notices and distribution rights before publishing installers.
