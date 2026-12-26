# FORGE handoff: project intake UI (ADR-0016, slice C)

- **Owner:** FORGE (Sonnet), assigned by GIDEON. **Date:** 2026-12-26.
- **Branch:** `claude/project-thread-muazo6`. Not committed, not pushed.
- **Status:** PARTIALLY VERIFIED. Native tests and the wasm builds pass, and the page was driven in headless Chrome
  against a **mocked** backend. It has not been run against the real core or in the Tauri window.

## Scope and behaviour

- Projects page, any open project (scratch included): "Fichiers du projet" with three drop areas, each also a button.
  `pick_intake_files` then `ws_intake_add`; if that command fails, the page's own file input opens.
- Dropped or chosen `File`s are sent with `ws_intake_write` in 2 097 150-byte slices, one file at a time. A failed
  file or a dropped folder is listed by name; the others continue.
- Review: files (kind, the core's tick via `ws_intake_tick`, reading options, what an `.avoffice` file would add,
  one-sentence reason and a button to the cable sheet review when `review` is `columns` or `replaces`), products by
  department with their sources, "Non ajouté par défaut", video and LED preset, audio preset, counts,
  "Appliquer" / "Tout retirer", every result (failed ones and subject `intake` included).
- Session and revision: choices carry both. Apply is disabled, with the reason shown, while an upload or a
  tick/read/add is pending. A refusal reloads `ws_intake_state` and then shows the core's sentence. A new session
  resets the page state and stops the queue; Discard also stops it.
- A file dropped anywhere else in the app is refused (window guard, `Files` drags only).
- While an apply is writing and until `ws_state` is read back, other `ws_*` commands are refused with a message, so
  no page can save its older document over the additions. Adding a drawing resets the canvas as `ws_add_drawing` does.
- Lengths are typed with a unit (`parse_length_text`). An untouched size from the core is sent back as the same
  micrometres. A missing size stays empty and blocks a ticked screen.
- Layout: with the intake shown, the start panel spans the width at its own height and the intake takes the wide
  column under it; totals stay on the right. Without it, the page is unchanged.

## Files

- Added: `apps/desktop-ui/src/intake_ui.rs`, `apps/desktop-ui/intake.css`, `apps/desktop-ui/tests/intake_ui.rs`, this file.
- Edited: `apps/desktop-ui/{Cargo.toml (web-sys features),index.html}`,
  `src/{lib.rs,app.rs,shell.rs,sections.rs,i18n_en.rs (appended only)}`.
- `api.rs` not needed (`sf_call` already exists). `style.css` not touched.

## Decisions and assumptions

- `IntakeSourceDto.file` is the file **name**, so two staged files with the same name cannot be told apart.
- A screen or projector follows its product until the operator touches it. A screen also needs width, height and
  pixels; a wall needs tile, columns and rows; a wall already present is off by default.
- Microphones are offered only when a microphone product is listed; naming console channels is independent of adding
  the microphones as gear.

## Stale-document trace (after apply)

- VERIFIED by reading the code: Gear, rack, IP, gear list, rigging, LED, lighting and media server pages derive the
  documents from the `ProjectCtl` signals that `apply_ws` sets; their thread-locals hold selection only. LED edits
  parse the current signal at edit time.
- Audio keeps a copy of the console (`KEPT`). On remount or on a signal update, saved strips replace it, so strips
  written by the intake are loaded. The window that remained (a save while the apply was in flight) is closed by the
  refusal described above. An audio edit made in that window is lost, with the message shown.
- Older behaviour, not changed (outside this slice): when the open project has no saved strips, `KEPT` can still hold
  the previous project's console, and editing it saves it into this project.
- NOT RUN: no test or smoke run exercises the Audio page across an apply, or the refusal message itself.

## Checks

| Check | Result |
|---|---|
| `cargo test -p cablepath-desktop-ui -j2` | VERIFIED: 50 suites ok, 444 tests passed |
| `cargo clippy -p cablepath-desktop-ui --no-deps --all-targets` | VERIFIED: three older warnings elsewhere, none in intake files |
| wasm32 build (`--no-default-features --features tauri`) and demo-feature check | VERIFIED (one older unused-import warning) |
| `rustfmt --check` on `intake_ui.rs`, its test, `app.rs` | VERIFIED |
| Headless Chrome, wasm-bindgen build, mocked `__TAURI__` | VERIFIED: see below |
| Real core, Tauri window, native file dialog, OS drag from a file manager, folder drop, Windows | NOT RUN |

Smoke, against the mock: drop outside the areas and on the Audio page is default-prevented with `dropEffect` none and
no write; area drop uploads; tick sends `ws_intake_tick`; lists disabled during a pending read; blank wall tile; picker
error and refused file shown; Discard mid-upload; project switch mid-upload; Apply disabled with reason while sending;
a changed revision reloads the state and shows the sentence; `replaces` sheet cannot be ticked; `adds` shown; failed
results shown. The script and `wasm-bindgen-cli` lived in the session scratchpad, not the repository.
(A "URL unchanged" check for stray drops was discarded: a control page without the guard did not navigate either.)

## Open risks / for GIDEON

- IPC names and arguments, `ws_intake_tick` included, were not re-checked by a real round trip.
- The cable sheet review button opens the existing card on Reports with the staged path. NOT RUN end to end.
- `app.rs` shows a large diff: rustfmt re-indented `invoke_ws` once a statement was added to it.
- A file named `/t.py` (empty, outside the repository) was created by mistake during this task; removal was denied
  by the safety check, so it is left for the user.
- Seen, not mine: a shortcut-help rule in `style.css` (`.help`) also matches the small "?" help.

## Skills used

None invoked; checks run directly.

## Last review round (page)

FORGE C finished; FORGE (core) took over the page. Not committed. GIDEON reports having driven the page against the
real core in Chromium with a synthetic show before this round's two additions.

- `.avoffice` cables shown as "liaison(s)"; a document's `note` shown as "Aucun équipement lu : ...".
- Cancel button while a first upload runs and nothing is listed (`intake-cancel`).
- When the project cannot be read after an apply, saves stay blocked until it is opened again (or the window is
  reloaded), and the message says so.
- Group headers have a drawn triangle (a flex `summary` loses the marker); no text, so the name is unchanged.
- After projector setups were added, a button to "Gréage et optique".

Each has a failing-then-passing test in `apps/desktop-ui/tests/intake_ui.rs` (the triangle test only reads the CSS;
the `app.rs` hook is checked by the wasm build, its helper by a test).

Checks: `cargo test -p cablepath-desktop-ui` VERIFIED (450 passed), wasm32 build VERIFIED. The page was NOT RUN in a
browser after these changes, so the triangle's look and the cancel button mid-upload are UNVERIFIED on screen.
`app.rs` shows a re-indented `invoke_ws` again (rustfmt).

## Storage & Cleanup Report

- Disk space before session: 58 G free (first `df` of this task).
- Disk space after session: 48 G free.
- (Measured again at the end of the follow-up rounds: 48 G free, `target/` 11 G.)
- Storage recovered: none.
- Build artifacts removed: none. The other slice shares `target/`, so nothing was cleaned.
- Remaining oversized directories: `target/` 11 G (over the 10 GB total flag).
- Skipped: `cargo clean` (not justified mid-integration). `wasm-bindgen-cli` 0.2.129 was installed in the session
  scratchpad for the smoke run, outside the repository.
- Recommended: prune `target/debug/incremental` after integration.
