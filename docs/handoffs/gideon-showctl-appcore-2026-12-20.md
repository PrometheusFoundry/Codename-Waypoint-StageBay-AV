# Handoff: show control in the app layer (ADR-0009 slice 3a), 2026-12-20
Owner: GIDEON (Sonnet 5.5; no sub-agents, no CRITIC review yet).
Scope: DTOs (`CueDto`, `FixtureDto`, `CueListDto`, `CueProblemDto`), `app-core::showcontrol` (mapping, problems, engine cues), `ProjectWorkspace::set_cue_list`, `WorkspaceStateDto.cue_list` and `.cue_problems`, Tauri command `ws_set_cue_list`, UI api helper `ws_cue_list_args`. `show` (Live Mode's run of show) now comes from the cue list; the old run-of-show editor refuses to flatten a cue list that has lights, OSC, waits or continue modes. `showctl::resolve` now refuses a fixture name used twice.
Checks: showctl + app-core + app-dto tests 228 passed, 0 failed; clippy -D warnings clean on those crates; `cargo check -p cablepath-desktop-tauri` passes (needed apt libwebkit2gtk-4.1-dev, libgtk-3-dev); desktop-ui tests pass (spot read of first results); fmt clean. VERIFIED (Linux cloud).
NOT RUN: wasm build of the UI, a real window, Windows, macOS, French/English catalog scan test for new strings (core strings are French by design), any DMX or OSC sending.
Known gaps: no Show Control screen yet (UI only has the api helper), no persistence of "played" marks, the cue engine runs only in tests.
Next: slice 3b, Show Control workspace UI (cue list editor, standby, GO driven by the clock Live Mode already has, patch editor, dashboard).
