# Handoff: NDI video preview (ADR-0019 slice 4)

- Owner: Claude (cloud session). Date: 2026-12-28.
- Scope: preview one NDI source (reduced picture, size, ratio, frame rate, alpha). No output to a screen, no audio.

## Files changed
`app-core/src/ndirecv.rs` (+ tests), `libloading` dependency (ISC, already in the lockfile), DTO `NdiPreviewDto`, Tauri `ndi_preview_start` / `stop` / `status`, helper entry in `apps/desktop-tauri/src-tauri/src/main.rs`, page `sources_ui.rs`, texts, `webhost` example.

## Design
- No NDI file is shipped. The runtime is looked up in `NDI_RUNTIME_DIR_V6` / `V5`, or `/usr/local/lib` and `/usr/lib`.
- The library runs only in a helper process that writes preview pictures (max 480 px wide, about 5 per second) to its standard output. It ends when the preview is stopped, the page is left, or the application closes.
- A missing runtime, a library error or a helper crash is shown on the page.

## Checks
| Check | Result |
|---|---|
| tests: desktop-ui, app-dto, app-core | VERIFIED, 880 passed |
| Tauri check, wasm32 release build | VERIFIED |
| Browser run on Linux with a fake sender and a stand-in library (picture moves, facts, stop, leaving the page ends the helper) | VERIFIED |
| Real NDI library or sender, Windows, macOS, real Tauri window, workspace-wide suite | NOT RUN |

## Known limits
- **The C structure layouts and signatures are UNVERIFIED.** They were written without the SDK headers; the stand-in library is built from the same declarations, so it proves only the plumbing. Check them against `Processing.NDI.structs.h` and `Processing.NDI.Recv.h` before trusting a real run.
- The preview connects to the announced address; the network card chosen for listening does not apply to it.
- The full SDK agreement was not read. Nothing ships an NDI DLL.

## Next step
Check the declarations against the official headers, test on the PC with a real sender, then send a source to its assigned screen.

## Storage & Cleanup Report
Disk before: about 21 GB free of 252 GB. After: about 11 GB. Removed: nothing (cloud box, reclaimed with the session). Oversized: `target/`. Recommended: `cargo clean` before the next large build.

## What is left
Verify the C layouts against the SDK headers, test with real NDI on the PC, send a source to its screen, NDI audio, then the rest of the NDI, audio and lighting list.
