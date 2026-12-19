# Handoff: labels from takeoff rows (stage 3a) — 2026-12-19
Owner: GIDEON (Sonnet, direct). Scope: `cablepath_export::label_records` turns takeoff rows into `cablepath_labels::LabelRecord` (fields cable, from, to, type, connector, length, status, notes). Unresolved cable: length `?`, status `non résolu`.
Checks: `cargo test -p cablepath-export` all pass (incl. new `tests/labels.rs`); clippy `-D warnings` clean on export. UI, PDF sheet NOT RUN / not built.
Next (3b): PDF label sheet through `crates/export` (draw `layout()` placements), then a UI action. Avery sizes still UNVERIFIED on paper.
