# Handoff: GIDEON, VS Code workspace and project-store wiring (M1.2 increment 2)

- **Owner:** GIDEON (orchestrator, PC session), working directly with no sub-agents
- **Date:** 2026-11-17
- **Requested by:** Mubeen ("continue and use the gideon architecture and software to start creating the vscode and the program")
- **Branches:**
  - `feat/vscode-workspace` (645dd03), from `feat/project-store` (df306b6, PR #5)
  - `feat/project-store-wiring`, on top of it (this commit)
- **Status:** PARTIALLY VERIFIED. All Rust checks pass, including the Tauri crate. The UI is not wired, and the app has not been launched with the new commands.

## A. Gideon (the orchestration app)

- I launched `%LOCALAPPDATA%\Gideon\gideon.exe` through a one-off scheduled task, so it runs outside the Claude Desktop package as `CLAUDE.md` requires, and then deleted the task. It runs as PID 45060. VERIFIED with `tasklist`.
- Registering CablePath-AV on a Gideon board is a GUI step: the "Open project" folder picker (`src/main.ts` `openProject`). There is no command-line flag for it, and `boards.json` is never edited by hand. Mubeen does this step.

## B. VS Code workspace (`.vscode/`)

| File | Content |
|---|---|
| `extensions.json` | rust-analyzer, Even Better TOML, CodeLLDB, Tauri |
| `settings.json` | rust-analyzer runs clippy on save, excluding `cablepath-desktop-tauri` (see Decisions). Format on save is on, and `target/` is hidden. |
| `tasks.json` | Workspace tests (no Tauri, `-j 2`; the default test task), fmt check, clippy `-D warnings`, trunk builds (demo, and the tauri feature), `cargo tauri dev`, `cargo tauri build`, and a debug build of the Tauri app |
| `launch.json` | LLDB configurations for the Tauri app (debug build) and for the project-store tests |

The files contain no absolute or user paths, and `.gitignore` does not exclude `.vscode/`.

## C. Store wiring

- `crates/app-core` now depends on `cablepath-project-store`. It adds:
  - `StoreProject`, which implements `ProjectSource` over the saved routes, with `synthetic: false`
  - `create_project`, `open_project` and `save_synthetic_demo`
  - the `AppError` variants `InvalidProjectPath` and `Store`
- Paths must end in `.cablepath`, and this is checked before the file system is touched.
- The calculation code moved into a shared `calculate_dto` helper, so the synthetic and stored projects run the same code path.
- In the Tauri shell (`apps/desktop-tauri/src-tauri/src/lib.rs`), the source is now a `Mutex<Box<dyn ProjectSource>>`. There are three new commands, `create_project(path)`, `open_project(path)` and `save_synthetic_demo(path)`; each switches the active source and returns its route list.
- The CSP and capabilities are unchanged: no plugins, and the app's own commands only.
- The UI is unchanged. No buttons call the new commands yet.

## Decisions

- **The Tauri crate is excluded from on-save checks.** `tauri::generate_context!()` needs `apps/desktop-ui/dist` at compile time, and that folder is missing on a clean clone. To check the crate, run the "trunk: build (tauri feature)" task first.
- **`synthetic: false` for stored projects**, as the brief asked. The store does not record where data came from, so a saved synthetic demo is recognisable only by its `SYNTHETIC:` labels, and the UI's synthetic banner will not show for it. Recording provenance in the store is a follow-up.
- **There is a dev-dependency cycle**: project-store's tests use app-core's synthetic data, and app-core now depends on project-store. Cargo allows this. It is safe because no project-store types cross back into those tests.

## Checks (PC, Windows, rustc and clippy 1.100.0)

| Check | Result |
|---|---|
| RED: `cargo test -p cablepath-app-core --test store_project` against the `unimplemented!()` stub | 0 passed, 6 failed (as expected) |
| GREEN: same command | 6 passed, 0 failed |
| `cargo fmt --check` | VERIFIED, exit 0 |
| `cargo clippy --workspace --exclude cablepath-desktop-tauri --all-targets -- -D warnings` | VERIFIED, exit 0. One cargo warning that predates this work: an unused `serde_json` dependency in app-dto. |
| `cargo test --workspace --exclude cablepath-desktop-tauri -j 2` (the same command as the VS Code test task) | VERIFIED. 82 passed: domain 3+30, app-core 5+6, app-dto 6, desktop-ui 23, project-store 9 |
| `cargo check -p cablepath-desktop-tauri` and `cargo clippy -p cablepath-desktop-tauri -- -D warnings` | VERIFIED, both exit 0. Run with an empty placeholder `apps/desktop-ui/dist`, removed afterwards. The real frontend was not built. |
| VS Code JSON files parse (JSONC comments stripped) | VERIFIED |
| VS Code opened on the worktree | UNVERIFIED (`code` exited 0) |
| Launching the app and calling the new commands from the UI | NOT RUN |
| Independent review (CRITIC) | NOT RUN |

## Known issues

- No UI uses the new commands yet. The app still starts on synthetic data.
- Provenance is not stored (see Decisions).
- There is no lock against two processes opening the same project.
- Builds on this PC need about 3 GB of free commit memory. They failed at 0.6 to 0.85 GB.
- Pushing is refused by the PC's auto-mode check unless Mubeen approves it in his own words or adds an allow rule.

## Next step

1. Mubeen: in Gideon, Open project, then pick `C:\Users\m.ahmed\CablePath-AV`.
2. Push `feat/vscode-workspace` and `feat/project-store-wiring` once approved, and open draft PRs stacked on PR #5.
3. Add a minimal UI: "Open project…" and "Save demo as project…". This needs a native folder picker, so decide between `tauri-plugin-dialog` (a new permission) and a path text field.
4. Run a CRITIC review of PR #5 and of this branch.

## Agents, models, skills

- Agents: none invoked. All of the work was done by the GIDEON session itself.
- NVIDIA: not used.
- Skills: none invoked through the Skill tool. TDD (RED, then GREEN) was followed manually.
