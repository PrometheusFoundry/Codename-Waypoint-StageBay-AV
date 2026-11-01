# Handoff: DT-014 Tauri 2 shell and DT-013 review fixes

- **Task ID:** DT-014
- **Owner:** FORGE (delegated by GIDEON), 2026-11-01, branch `feat/tauri-shell`. Nothing committed.
- **Status:** PARTIALLY VERIFIED. All automated checks pass on Linux; nothing was run on Windows, in a real webview, or with `cargo tauri build` (CLI not installed).

## Objective
Part 1: fix DT-013 review findings F1, F2, F4, F5, F6, F7, F8. Part 2: Tauri 2 shell with `list_routes` / `calculate_route` over a pure `app-core`, and a `tauri` feature in the Leptos UI that uses real `invoke`.

## Verified accomplishments
- F1: `Breakdown` uses one rule (`components::shows_resolved`: `resolved` AND measured path AND required length AND selected stock). When false it shows a **NOT RESOLVED** marker beside the totals and an alert with the Error findings (or a message if the core gave none). Numbers still shown if present. Tested with a core-generated result from catalog [0 m, 30 m] (`STOCK_CATALOG_INVALID`, new fixture `stock-invalid.json`).
- F4: domain `CalculationResult.unresolved_segments: Vec<UnresolvedSegment{segment_id, source, reason}>` in route order; DTO mirror `unresolved_segments`; each rendered as a row marked UNRESOLVED instead of a length. Golden tests appended. Rows are appended after the contributions (the domain does not record interleaved positions).
- F5: `measured_path_um` and `required_length_um` need an explicit `null` (custom `deserialize_with`; missing key is an error, tested). Route badge uses `shows_resolved`; test for `resolved:true` + null required renders UNRESOLVED.
- F2: `demo` feature (default) compiles fixtures and shows the "SYNTHETIC SAMPLE DATA" banner; the `tauri` feature excludes fixtures (checked: tauri wasm contains no `R-001`, `synthetic.dxf` or `CAT-` strings). Contract fixture path fixed.
- F6 `:focus-visible` on route buttons. F7: header shows `Engine <version>`; source cells show segment_id/rule_id; `RuleKind` shown as Vertical transition / Slack / Service loop / Allowance.
- F8: ui-contract rule 2 and the stale truncation sentence in `forge-leptos-ui-2026-10-25.md` corrected.
- New `crates/app-core`: `ProjectSource` trait, `AppError` (serialises as a string), `SyntheticProject` (R-001, R-002, R-003, labels start "SYNTHETIC"). Tests: list order, unknown id error, results equal committed fixtures.
- `apps/desktop-tauri/src-tauri`: commands `list_routes`, `calculate_route`; `tauri.conf.json` with `frontendDist ../../desktop-ui/dist`, `withGlobalTauri: true`, CSP `'self'` plus IPC origin only, bundle targets nsis+msi, WebView2 `offlineInstaller`. Added to the workspace because it builds here.
- UI `tauri` feature: `api::list_routes` / `api::calculate_route` via wasm-bindgen `window.__TAURI__.core.invoke`; `App` loads the list then calculates every route.
- Docs: ui-contract updated (list_routes contract, rules 2, 3, 6, `unresolved_segments`); ADR-0002 got an appended "Implementation notes" section.

## Files changed
Modified: `Cargo.toml`, `Cargo.lock`, `.gitignore` (adds `apps/desktop-tauri/src-tauri/gen/`), `crates/domain/{src/lib.rs,tests/golden.rs}`, `crates/app-dto/{src/lib.rs,tests/dto.rs}`, `apps/desktop-ui/{Cargo.toml,style.css,src/{api,components,format}.rs,tests/render.rs,fixtures/{resolved,unresolved}.json}`, `docs/ui/ui-contract.md`, `docs/decisions/ADR-0002-desktop-stack.md`, `docs/handoffs/forge-leptos-ui-2026-10-25.md`.
New: `crates/app-core/**`, `apps/desktop-tauri/src-tauri/**` (Cargo.toml, build.rs, tauri.conf.json, capabilities/default.json, src/{main,lib}.rs, placeholder icons), `apps/desktop-ui/fixtures/stock-invalid.json`, this handoff.

## Verification (Linux sandbox)
- `cargo test --workspace`: all ok. domain 26 passed (golden tests included, 2 new), app-core 4, app-dto 6, desktop-ui render 13.
- `cargo fmt --all -- --check`: OK.
- `cargo clippy --workspace --all-targets -- -D warnings`: Finished, no warnings (includes the Tauri crate).
- `cargo build --target wasm32-unknown-unknown -p cablepath-desktop-ui`: Finished (default features). Same with `--no-default-features --features tauri`: Finished.
- `trunk build --release` (default and with `--no-default-features --features tauri`): success.
- `cargo build -p cablepath-desktop-tauri`: Finished, after `apt-get update` and `apt-get install libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev librsvg2-dev` (sandbox only).
- NOT RUN: `cargo tauri build`/`dev`, launching the window, any Windows build or bundle (nsis/msi/offline WebView2), browser visual check, whether Trunk's inline init script passes the CSP in the real webview.

## Decisions
- Exact versions: `tauri =2.12.4` (2026-10-14, the newest 2.x at least two weeks old; 2.12.5 is 2026-10-21), `tauri-build =2.7.3` (2026-10-14), `wasm-bindgen =0.2.129`, `wasm-bindgen-futures =0.4.79`, `js-sys =0.3.106` (match Cargo.lock). Tauri 3.0 alphas rejected.
- Shape change forced a minimal edit of two existing expectations in `crates/app-dto/tests/dto.rs` (added the `unresolved_segments` key to the expected JSON). No other existing test was edited. GIDEON should confirm this is acceptable.
- `RouteSummary` lives in `app-dto` (so the wasm UI can deserialise it); `app-core` re-exports it. `calculate_route` drops `project_id` (single open project).
- Added a third synthetic route R-003 (invalid catalog) so F1 has a core-generated fixture.
- The workspace now includes the Tauri crate, so `cargo test/clippy --workspace` on Linux needs the webkit2gtk-4.1 dev packages. Move it to `exclude` if CI lacks them.
- Tauri build order: trunk with tauri features must run before building the Tauri crate (dist is embedded); no `beforeBuildCommand` set because its working directory was not verified.
- Icons are generated blue placeholders. WebView2: `offlineInstaller`; `fixedRuntime` is the documented alternative.

## Model/agent usage
FORGE subagent, model `claude-sonnet-5-5`. No other agents or external models. Skills not invoked.

## Outstanding work
- Windows build, bundle and offline-install test; real icons; CSP check in the live webview; `cargo tauri` CLI flow and a `beforeBuildCommand`.
- The tauri build serves synthetic data and shows no banner (labels say SYNTHETIC); replace with the SQLite project store.
- Pin wasm-bindgen/wasm-opt for offline builds (carried over).

## Next actions
1. GIDEON reviews and commits (Cargo.lock is large).
2. Install `cargo tauri` on the Windows PC and run `cargo tauri dev` to see the window.
