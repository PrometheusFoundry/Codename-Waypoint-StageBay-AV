# Coder handoff: PR #1 review fixes (DT-017)

- **Owner:** coder subagent (FORGE role, `claude-sonnet-5-5`), directed by GIDEON. **Date:** 2026-11-01.
- **Scope:** findings I1-I4, M1, M3, M4 of `critic-pr1-review-2026-11-01.md`. M2 NOT done (see Known issues).

## Files changed
README.md; `apps/desktop-tauri/src-tauri/{tauri.conf.json,capabilities/default.json}`; `apps/desktop-ui/src/{api,components,format}.rs`; `apps/desktop-ui/tests/render.rs`; `crates/app-dto/src/lib.rs`; `crates/app-core/{src/lib.rs,tests/synthetic.rs}`; `docs/ui/ui-contract.md`; `docs/decisions/ADR-0002-desktop-stack.md`; `docs/model-registry.md` (DT-015..017). Added unchanged: critic and tester handoffs.

## Decisions
- I2: `beforeBuildCommand` object form `{script, cwd}`. tauri-cli 2.12.4 sets the process cwd to `src-tauri` before the hook, so `cwd` `../../desktop-ui` resolves like `frontendDist`; the default cwd would be `apps/desktop-tauri`.
- I3: `RouteSummary.synthetic` required (no serde default). `any_synthetic` and `calculate_route_args` are pure and ungated; `load_entries` now returns `(entries, synthetic)`.
- I4: `format_metres` exact, no rounding; whole mm keeps 3 decimals, otherwise 6.
- M1: `shows_resolved` also needs empty `unresolved_segments` and no Error finding; one test per clause.
- M3: permissions `[]`; CSP drops `data:` and `font-src` (no fonts, no `url()`, no `<img>` in UI source or style.css), adds `object-src/base-uri/form-action 'none'`.
- M4: ui-contract React/@tauri-apps text fixed; `load_entries` errors on `route_id` mismatch.

## Checks
- RED seen: app-core test failed to compile (`no field synthetic`) before the DTO change. The UI tests were written in the same step and not run separately red.
- `cargo test --workspace --exclude cablepath-desktop-tauri`: all pass (app-core 5, app-dto 6, ui render 23, domain 3 + golden 26). Fixtures unchanged.
- `trunk build --release --no-default-features --features tauri`: ok. `cargo check -p cablepath-desktop-tauri`: ok.
- NOT RUN: `cargo fmt --check` and `cargo clippy` (rustfmt and clippy components not installed for the stable toolchain; installing is forbidden). `cargo tauri build`, window check, empty-permissions behaviour in a live window.

## Known issues
- M2 not done: `overflow_in_rules_keeps_measured_path` (crates/domain/src/lib.rs) pins `measured_path == Some(i64::MAX)`; capping every sum at 2^53 um contradicts it. ui-contract rule 2 now states the true behaviour (only `length_from_units` caps). Decision needed: cap only `required_length`, or change that test.
- Empty `permissions` unverified in a live window; if `invoke` fails, restore `core:default`.

## Next step
GIDEON: decide M2; run fmt/clippy where installed; have tester build and check the NSIS shell window (list loads, banner, calculate).
