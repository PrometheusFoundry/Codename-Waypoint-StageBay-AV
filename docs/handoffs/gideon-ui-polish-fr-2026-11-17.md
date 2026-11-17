# Handoff: French error messages and title-bar path (GIDEON, cloud)

- **Owner:** GIDEON (cloud session) · **Date:** 2026-11-17
- **Branch:** `feat/ui-polish-fr`, based on `feat/tauri-shell` (after PRs #10 and #11 merged)
- **Scope:** the two nits found in the Windows window check of the Command Center:
  English path/store errors (review finding F9) and a long project path in the title bar.

## Changes
- `crates/app-core/src/lib.rs`: `AppError` messages are French (they reach the UI as-is
  through `Serialize`). Each `StoreError` variant maps to a stable French message;
  OS and SQLite text stays in its original wording after "détail :".
- `apps/desktop-ui`: title bar shows only the project folder name
  (`format::project_folder_name`, handles `\` and `/`), full path in the tooltip;
  CSS ellipsis caps its width.
- Tests: `errors_shown_in_the_ui_are_french` (app-core), updated
  `unknown_route_id_is_an_error_not_a_guess`, new
  `title_bar_shows_the_project_folder_name_with_the_full_path_as_tooltip` (UI).

## Checks
| Check | Result |
|---|---|
| `cargo test --workspace --exclude cablepath-desktop-tauri` | VERIFIED, pass |
| `cargo test -p cablepath-desktop-ui --features demo` | VERIFIED, 42 pass |
| clippy `-D warnings` (workspace, UI demo, UI tauri wasm32), fmt | VERIFIED, clean |
| Tauri window on Windows | NOT RUN (PC) |

## Known issues
- Rule names in the synthetic data ("Vertical rise", "Slack") stay English: they are data.

## Next step
M1.3: source registration with SHA-256 (originals preserved, fingerprint recorded).
