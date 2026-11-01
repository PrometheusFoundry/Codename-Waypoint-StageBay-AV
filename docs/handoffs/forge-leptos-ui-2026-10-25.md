# FORGE handoff: DT-012 Leptos UI replaces React (2026-10-25)

- **Task ID:** DT-012
- **Owner:** FORGE (delegated by GIDEON)
- **Status:** PARTIALLY VERIFIED. Native tests, fmt, clippy, wasm build and `trunk build --release` pass. The built page was NOT opened in a browser (none in the sandbox), so wasm runtime behaviour and layout are unchecked. Not committed.

## Objective
Replace the React screen with a Leptos CSR (wasm) screen with the same behaviour and look, per the 2026-10-25 ADR-0002 amendment.

## Verified accomplishments
- New crate `apps/desktop-ui` (`cablepath-desktop-ui`, edition 2024, workspace member). Uses `cablepath-app-dto` for all result types; no duplicated types.
- `format_metres(i64)`: integer division only. Rounding is **half away from zero to the millimetre** (1 um -> "0.000 m", 999_999 -> "1.000 m"), the same convention as the core's unit conversion and the same as `toFixed` for these cases. [Corrected in DT-014; this line earlier wrongly said truncation.] A negative value that truncates to 0 shows no sign.
- Components `RouteList`, `Breakdown`, `FindingsPanel`, `App`; `findings::sort_findings` (stable Error>Warning>Info). Null measured path / required length / unselected stock render a prominent `UNRESOLVED` (class `unresolved`) and the blocking Error findings are shown; no number appears. No length arithmetic in the UI.
- `style.css` copied unchanged from the React app (tokens, dark mode, 3-column grid stacking under 800px).
- Data: the two fixtures are embedded with `include_str!` from `apps/desktop-ui/fixtures/` (moved with `git mv`); the app-dto fixture writer/drift test path now points there. `api::calculate_route` is a TODO stub behind feature `tauri` that returns `Err` (never fabricates data). The app currently shows fixtures only; route listing is still undecided.
- app-dto: added `Deserialize` to all DTOs (`Clone` and `PartialEq` already existed). Serialization unchanged; fixture drift test passes.
- React app `apps/desktop` deleted (history in git); its `.gitignore` lines removed; `apps/desktop-ui/dist/` added.
- `docs/ui/ui-contract.md`: TypeScript section now says Rust app-dto types are authoritative.

## Files changed
Modified: `Cargo.toml`, `Cargo.lock`, `.gitignore`, `crates/app-dto/src/lib.rs`, `crates/app-dto/tests/dto.rs`, `docs/ui/ui-contract.md`.
New: `apps/desktop-ui/{Cargo.toml,Trunk.toml,index.html,style.css,src/{lib,main,api,components,findings,format}.rs,tests/render.rs}`, fixtures (moved), this handoff.
Deleted: all of `apps/desktop`.

## Verification
- `cargo test --offline --workspace` (after `cargo fetch`): all `ok`; domain 24, golden 3, app-dto 3, desktop-ui render tests 4 (format_metres cases incl. i64::MIN; resolved fixture shows 25.900 m and 30.000 m in core order; unresolved shows exactly "UNRESOLVED" with no digits or " m" in the three cells, SEGMENT_UNRESOLVED blocker shown and the Warning excluded; findings order E1,E2,W1,W2,I1,I2). Components are rendered through Leptos SSR (`to_html()`), enabled by a dev-dependency `ssr` feature next to `csr`.
- `cargo fmt --all -- --check`: OK.
- `cargo clippy --offline --workspace --all-targets -- -D warnings`: clean.
- `cargo build --target wasm32-unknown-unknown -p cablepath-desktop-ui`: Finished.
- `trunk build --release` in `apps/desktop-ui`: success, `dist/` has index.html, ~317 KB wasm, JS glue, CSS.
- NOT RUN: browser/visual check, Tauri path, wasm unit tests.

## Decisions (exact versions)
- leptos `=0.8.22` (published 2026-10-05, stable, 20 days old). 0.9.0-rc0/beta are newer but pre-release, so rejected. Resolved by Cargo.lock: leptos_dom 0.8.8, reactive_graph and others per lock.
- trunk 0.22.0 (`cargo install trunk --locked --version 0.22.0`); rustup target wasm32-unknown-unknown (rustc/cargo 1.97.0).
- Trunk downloaded wasm-bindgen 0.2.129 and wasm-opt version_131 at build time (network). For an offline Windows build, pre-install these tools; GIDEON should note this against the offline rule (build-time only, not runtime).
- Native tests need no `ssr` feature on the crate itself; it is dev-only so the shipped wasm uses `csr` only.

## Model/agent usage
FORGE subagent, model `claude-sonnet-5-5`. No other agents, external models or skills used.

## Outstanding work
- Open `dist/` in a browser and screenshot; confirm layout parity and dark mode.
- Tauri 2 `invoke` binding, `list_routes` contract, `src-tauri` shell, Windows build.
- Pin wasm-bindgen/wasm-opt versions for reproducible offline builds.

## Next actions
1. GIDEON serves and screenshots `dist/`, reviews, commits.
2. Decide route-listing in the contract.
