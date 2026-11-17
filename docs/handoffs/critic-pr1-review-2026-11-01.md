# CRITIC review of PR #1 (DT-014 and 84d4ece)

- **Task:** DT-015. **Status:** PASS WITH FINDINGS (0 blocking, 4 important, 4 minor).
- **Owner:** CRITIC on `claude-opus-5-5` (self-reported). Recorded by GIDEON, because CRITIC cannot write files.
- **Date:** 2026-11-01. **Method:** source review only. CRITIC ran nothing.
- **Independence limit:** FORGE (Sonnet) wrote DT-014, so that part had a different reviewer model. The same model wrote 84d4ece and the Tauri banner, so that review is not model-independent.

## Findings

| ID | Severity | Finding | Fix |
|---|---|---|---|
| I1 | Important | `dist` is gitignored and the Tauri crate is a workspace member, so `cargo test --workspace` panics in tauri-codegen on a clean clone (GIDEON confirmed the panic in `tauri-codegen-2.7.4/src/context.rs`). | Document a gate that excludes the Tauri crate, then trunk, then the shell build. |
| I2 | Important | No `beforeBuildCommand`, and the UI defaults to the `demo` feature, so a plain trunk build then `cargo tauri build` can ship fixtures. Process gap; the current dist is correct. | Add `beforeBuildCommand`. |
| I3 | Important | The Tauri banner is inferred from a label prefix in `cfg(feature = "tauri")` code that `cargo test` does not compile, so a differently labelled synthetic source would show no banner (fail-open). The `routeId` key is untested too. | Explicit `synthetic` field, tested outside the feature gate. |
| I4 | Important | `format_metres` rounds to the millimetre: 25_000_400 um shows `25.000 m` with stock `30.000 m`, and 400 um shows `0.000 m`. | Show exact digits when the value is not a whole millimetre. |
| M1 | Minor | `shows_resolved` is under-tested and accepts `resolved: true` with unresolved segments or an Error finding. | Add the clauses, one test each. |
| M2 | Minor | `ui-contract.md` says the core caps at 2^53 um. Only `length_from_units` does; sums are uncapped and lengths pass through a JS number. | Refuse sums above 2^53 with `ARITHMETIC_OVERFLOW`. |
| M3 | Minor | `core:default` grants more than the app uses; the CSP has spare entries. | Try empty permissions; tighten the CSP. |
| M4 | Minor | Stale docs, and a summary paired with a result without checking `route_id`. | Fix docs; add a one-line guard. |

## DT-013 findings

- F1 and F2: PARTIALLY VERIFIED. F4, F5 (parsing) and F7: verified by reading only.
- F6: UNVERIFIED visually. F8: fixed for rule 2, not testable.
- F3 and one further item: UNVERIFIED. The registry counts 9 findings, the handoff lists 7, and no DT-013 review file exists, so the original list cannot be recovered.

## Found correct

- `connect-src 'self' ipc: http://ipc.localhost` and `wasm-unsafe-eval` are needed. No separate dev CSP, no devtools feature.
- `route_id` is an exact match; an unknown id is an error. No network plugins or http URLs in the UI source.
- Domain stays dependency-free; no UI arithmetic; no filled lengths.

## Not checkable by CRITIC

Running tests or builds, live CSP in WebView2, offline install, wasm binary contents.
