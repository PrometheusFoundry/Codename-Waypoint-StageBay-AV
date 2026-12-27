# Handoff: Live Operations phase 1 (ADR-0018)

- Owner: Claude (cloud session). Date: 2026-12-27.
- Scope: Overview page with pre-show checks of the one cue list. Read-only: opening it never fires a cue.

## Files changed
- `crates/liveops` (new, pure): `preflight`, `tally`, 7 tests.
- `apps/desktop-ui/src/liveops_ui.rs`, `tests/liveops_ui.rs` (4 tests), `Section::LiveOps` in the Show Control space, shell label and view, ctx_menu arm, English texts.
- `crates/app-dto/src/i18n_msg.rs`: English for the 7 check sentences.

## Checks and outcomes
| Check | Result |
|---|---|
| `cargo test -p cablepath-liveops` | VERIFIED, 7 passed |
| `cargo test -p cablepath-desktop-ui` tests liveops_ui, i18n, workspace_ui, render, palette, keymap | VERIFIED, all passed |
| `cargo test -p cablepath-app-dto` | VERIFIED, passed |
| wasm32 build, Tauri build, real window, Windows run, screenshots | NOT RUN (no gtk in the cloud box; no browser harness run this session) |
| workspace-wide clippy and full test suite | NOT RUN |

## Checks done by phase 1
Empty list, nothing armed, duplicate numbers, media cue without file, without output, unreadable media settings, unnamed armed cue. Disarmed cues are skipped.

## Known limits
- File existence on disk is not checked yet (needs a host command). Missing-file detection is the next slice.
- Outputs from the project (LED wall, gear) are not read yet.
- A media cue still in its empty default payload may show "unreadable media settings"; check against the Add row path before relying on it.
- No migration used (next free is 46).

## Next step
Phase 1b: host command that checks media files exist; list project outputs; screenshot of the page; Windows run. Then phase 2 (slides).

## Storage & Cleanup Report
- Disk space before session: NOT RUN (not measured at session start).
- Disk space after session: 56 GB free of 252 GB (`df`, 21% used); `target` 3.7 GB.
- Storage recovered: none; nothing removed.
- Build artifacts removed: none.
- Remaining oversized directories: none over 5 GB.
- Cleanup actions intentionally skipped: all (a targeted cleanup was not needed).
- Recommended maintenance: none.

## Slice 1b (same day, draft PR)
Added: `liveops::media_files` and `missing_checks` (3 tests), host command `ws_files_exist` (yes/no per path only; Tauri `lib.rs`, webhost harness arm, `api.rs`), a "Vérifier les fichiers" button on the page, English text. Results: `cargo test` liveops (10) and desktop-ui liveops_ui (5), i18n: VERIFIED. NOT RUN: Tauri build of `lib.rs` (no gtk in the cloud box, so the new command is uncompiled), real window, Windows run, screenshots. NOT DONE: listing the project's screens/outputs on the page. Next: slides (phase 2), cue kind `slide` reserved in the lower-third thread's migration 46; own tables at 47+.
