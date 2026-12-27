# Handoff: Signal and Control Engine slice 3 (ADR-0019)

- Owner: Claude (cloud session). Date: 2026-12-27.
- Scope: save which announced source goes to which screen, and warn.

## Files changed
`signalnet::RouteBook`; migration **47** `net_routes` (one JSON document) and `project-store/src/net_routes.rs`; `set_net_routes` in app-core; Tauri `ws_set_net_routes`; state field `net_routes`; Sources page route list; English texts; DROP lists in 4 store tests; `webhost` example.

## Behaviour
- Destinations are the project's LED walls and custom screens, identified by name. Renaming a screen leaves its route behind, reported as "screen not in the project".
- One source per screen. "Not announced" is only reported while listening.
- Nothing is sent to any screen: this records intent only.

## Checks
| Check | Result |
|---|---|
| tests: signalnet, project-store, app-core, app-dto, liveops | VERIFIED, 596 passed |
| tests: desktop-ui | VERIFIED, 481 passed |
| Tauri check, wasm32 build | VERIFIED |
| Browser run with real core and a fake sender (Linux): pick, warning, still there after reload | VERIFIED |
| Windows, real Tauri window, real NDI sender, macOS, workspace-wide suite | NOT RUN |

## Not done
Projectors, confidence monitors and processors from the gear list as destinations. Routes are not part of show-file departments or exports.

## Next step
PC test with a real NDI sender (with the Media Server and Flashback threads), then NDI receive for preview through the SDK runtime loaded at run time (needs the owner's decision on shipping the DLL). Next free migration: 48.

## Storage & Cleanup Report
Disk after: 26 GB free of 252 GB (64% used, 44 GB used). Before: 46 GB free. Removed: nothing yet. Oversized directories: `target/` in the cloud box (disposable, container is reclaimed). Recommended: `cargo clean` before the next large build.
