# Handoff: GIDEON, project toolbar and route provenance (M1.2 increment 3)

- **Owner:** GIDEON (orchestrator, PC session), working directly with no sub-agents
- **Date:** 2026-11-17
- **Requested by:** Mubeen ("go" on adding Open, New and Save buttons, then launching the app to check the whole flow)
- **Branch:** `feat/project-ui`, from `feat/project-store-wiring` (9725284). Committed locally, NOT pushed.
- **Status:** VERIFIED for the scope below (synthetic data only, Windows PC, debug build).

## What changed

| Area | Change |
|---|---|
| `crates/project-store` | **Migration 2** (append-only): `routes.synthetic INTEGER NOT NULL DEFAULT 0 CHECK (0/1)`. `StoredRoute.synthetic` is saved and loaded. Routes saved under v1 migrate as `synthetic = false` (unknown provenance is never claimed as sample data). `migration_sql(version)` is exposed for upgrade tests. |
| `crates/app-core` | `save_synthetic_demo` marks its routes as synthetic, and `StoreProject` reports each route's stored flag. A saved demo therefore keeps the SYNTHETIC banner. |
| `apps/desktop-ui` | A new `ProjectToolbar` component holds a `.cablepath` path text field and the buttons New project, Open project and Save synthetic demo, plus the active project path and a `role="alert"` error line. In the Tauri build, the buttons call `create_project`, `open_project` and `save_synthetic_demo`, then reload the route list from what they return. On error, the previous project stays active and only the toolbar shows the message. The demo (browser) build does not render the toolbar. The UI does no arithmetic. |
| `apps/desktop-ui/src/api.rs` | `project_path_args(path)` builds `{ "path": ... }`, and `project_command(cmd, path)` calls the command (tauri feature only). |
| `apps/desktop-ui/style.css` | Toolbar styles using the existing colour tokens and focus rings |

## Decisions

- **Plain text field rather than `tauri-plugin-dialog`.** A dialog plugin would add a plugin permission to `capabilities/default.json`, which currently grants none. Paths are validated in app-core (`.cablepath` only, checked before the file system is touched). A native picker can come later, as its own permission change.
- **The provenance flag is per route.** That matches `RouteSummary.synthetic` and keeps the banner rule "any route synthetic, never inferred from a label".

## Checks (PC, Windows, rustc and clippy 1.100.0, 4.0 GB of commit memory free)

| Check | Result |
|---|---|
| RED: provenance tests against stubs | project-store 5 failed of 11; app-core 1 failed of 6 (`saved_demo_keeps_its_synthetic_flag_and_labels`) |
| GREEN | project-store 11 of 11; app-core 6+5 |
| Toolbar render tests (5 new) | Pass, and desktop-ui is 28 of 28. These were written alongside the component, not RED first. |
| `cargo fmt --check` | VERIFIED, exit 0 |
| `cargo clippy --workspace --exclude cablepath-desktop-tauri --all-targets -- -D warnings` | VERIFIED. The only output is the cargo warning that predates this work (unused `serde_json` in app-dto). |
| `cargo clippy -p cablepath-desktop-ui --no-default-features --features tauri --target wasm32-unknown-unknown -- -D warnings` | VERIFIED, clean |
| `cargo test --workspace --exclude cablepath-desktop-tauri -j 2` | VERIFIED. 89 passed: domain 3+30, app-core 5+6, app-dto 6, desktop-ui 28, project-store 11 |
| `trunk build --release --no-default-features --features tauri` | VERIFIED. `dist/` has the wasm, js, css and index.html. |
| `cargo build -p cablepath-desktop-tauri` (debug) | VERIFIED |
| `cargo tauri build` (release exe and installers) | NOT RUN (the debug build was used for the launch check) |
| **Launch and end-to-end flow**, driven over WebView2's local CDP port (`--remote-debugging-port`, localhost only, set for this run) | VERIFIED: (1) the start-up screen shows the SYNTHETIC banner; (2) the path `...\demo.txt` is refused with "must end in .cablepath"; (3) Save synthetic demo to `%TEMP%\cablepath-ui-check\demo.cablepath` created `data/project.sqlite`; (4) Open project reopened it, with the active path shown, the banner still shown, R-001 Required length 25.900 m and Selected stock 30.000 m (CAT-2026-01), and 3 routes listed. Screenshot: `Downloads\cablepath-project-ui.png`. The app was closed and the temp project deleted afterwards. |
| New project on an empty path in the window | NOT RUN in the window (covered by the app-core test `new_project_is_empty`) |
| Independent review (CRITIC) | NOT RUN |

## Known issues

- There is no native folder picker; the path has to be typed (see Decisions).
- The project path input is not remembered between launches.
- There is no lock against two processes opening the same project.
- `cargo tauri build` (release, NSIS and MSI) was not rerun on this branch.
- The release exe has not been checked with the new toolbar.

## Next step

1. Mubeen approves pushing `feat/project-ui`, and a draft PR stacked on `feat/project-store-wiring`.
2. Run a CRITIC review of PR #5, the wiring branch and this branch together.
3. Then M1.3: source registration (SHA-256 of originals; originals never modified).

## Agents, models, skills

- Agents: none invoked. All of the work was done by the GIDEON session itself.
- NVIDIA: not used.
- Skills: none invoked through the Skill tool. The store changes followed TDD manually (RED, then GREEN).
- Tools: a scratch Node script (CDP over the built-in `WebSocket`) drove the window. It was not committed.
