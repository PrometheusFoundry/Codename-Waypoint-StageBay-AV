# Handoff: Production screens (show file UI)

- Owner: GIDEON (this session only; FORGE, ORACLE, CRITIC not invoked). Date: 2026-12-21. No migration.
- New `apps/desktop-ui/src/production_ui.rs` (self-contained) with `ProductionView` (pure props: state, inbox, person, callbacks) and `ProductionSection` (desktop build calls the backend; browser demo says it is desktop only).
- Hook kept additive: `Section::Production` (workspace_state.rs), listed last under the Project workspace; one label line and one match arm in shell.rs; `pub mod` in lib.rs; English entries appended to the end of i18n_en.rs; `sf_call` and `now_iso` added to the Tauri IPC in api.rs; `serde` added to desktop-ui dependencies (already in the lockfile).
- Pages: Dashboard (show info, departments with record counts and open notices, "add standard departments"), Departments (pick one: its modules, records, plus the list of plans and layers), Changes (inbox: acknowledge or "no impact" with an optional note, only on open notices), Reports (Master and each department, CSV/Excel/PDF), and a name field because the person is a typed name. The rights limit is stated on the page.
- Refusals from the backend (French, from the app core) appear as an alert; the page decides nothing itself.

## Checks
VERIFIED: desktop-ui builds natively in both configurations (default and `--features tauri`), clippy 0 warnings, full desktop-ui test suite passes (34 test binaries, 0 failed), including the i18n catalog test and 8 new render tests.
NOT RUN: the page in a window (no wasm target or display here, so layout and styling are unseen), the Tauri crate compile (no GTK libs), Windows, macOS.

## Known gaps
- No plan drawing view: layers are listed, drawing stays in Plans.
- Department workspace is a records table, not per-module editors; records are written by other screens or imports.
- No create-record or grant management screen yet; grants have commands but no page.
- The person field is not remembered between sessions.
- Tab names and style reuse existing classes only; no new CSS was added.
