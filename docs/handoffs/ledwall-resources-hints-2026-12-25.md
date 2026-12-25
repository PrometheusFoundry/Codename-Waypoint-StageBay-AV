# LED wall Resources: circuits needed and would-fit hint

- Owner: LED wall rebuild thread
- Date: 2026-12-25
- Scope: two Resources items of ledwalltool (MIT, Copyright (c) 2026 Sam Anderson).

## Files changed
- `crates/ledwall/src/analysis.rs`: `models_that_fit(report, processor_id)` lists catalog processors that can carry the processor's pixels, ports, canvas size and busiest port.
- `crates/ledwall/tests/models_fit.rs`: test.
- `apps/desktop-ui/src/ledwall_resources.rs`: "Circuits needed" table (walls by 120, 208 and 230 V, breaker and derate from settings) and a "Would fit on" hint on an over-limit processor card (or "No single model fits: split the walls").
- `apps/desktop-ui/src/i18n_en.rs` (one entry replaced, three added), parity matrix row 26.

## Decisions and limits
- Upstream's `Analysis.modelsThatFit` and `CircuitVoltage` are not in its public source, so the rule and the voltages (120, 208, 230) are StageBay's own. The fit rule ignores bit depth and backup mode: it compares the current load to each model's catalog limits. UNVERIFIED against upstream behaviour.
- Circuits needed = panels divided by `circuit_capacity` at that voltage, rounded up (no chain-link limit applied).

## Checks
- VERIFIED (Linux): `models_fit` test; desktop-ui `i18n` 7 and `ledwall_ui` 7; Chromium run against the real core: all walls on Processor 1 gives 18 ports needed and "Would fit on: Novastar VX2000 Pro, Novastar H5 ..."; circuits table has one row per wall. Screenshots: `ledwall-rebuild/slice4h`.
- NOT RUN: Tauri window, Windows, macOS, Swift app comparison, workspace clippy.

## Storage & Cleanup Report
- Disk: about 19 GB used of 252 GB before and after; nothing recovered or removed.
- Remaining oversized: `target/debug` about 8 GB (over the 5 GB flag); `cargo clean` skipped, not justified.
