# Handoff: labels crate (stage 2) — 2026-12-19
Owner: GIDEON (Sonnet, direct, no sub-agents). Scope: new `crates/labels` (pure model: sheet presets, `{field}` fill, layout with start slot, CSV of fields).
Checks: `cargo test -p cablepath-labels` 4 passed; `cargo clippy -p cablepath-labels --all-targets -D warnings` clean. Full workspace tests and the UI NOT RUN.
Known issues: Avery dimensions are UNVERIFIED against a printed sheet. No UI and no PDF yet.
Next: stage 3 — build `LabelRecord`s from the takeoff rows (from, to, length, type, tag) and add a PDF sheet through `crates/export`.
Source of ideas: ledwalltool `Labels.swift` (MIT). No code copied.
