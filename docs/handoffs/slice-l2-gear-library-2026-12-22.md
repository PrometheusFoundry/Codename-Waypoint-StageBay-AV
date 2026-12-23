# Slice L2a: library devices in the gear document

Owner: slice L thread. Date: 2026-12-22. Rows A4 to A7, A9, A15 (data and logic side; no page yet).

## Changes
- `gear`: `Item.library` (model, cards, lens) and `Patch.adapter`, both optional in JSON, so older documents load unchanged.
- `library`: `Family::from_label`, `Connector::from_label`.
- `app-core::device_library`: `place_device` (fixed ports in M1, one module per card, `A/IN1` style ids), `patch` (gear rules, then library family and adapter rules; refusals add nothing), `adapters` (count for the gear list), `wires` (patches as sub-diagram wires).
- No migration: placement lives in the existing gear JSON (migration 28). 34 to 37 stay free.

## Checks
`cargo test -p cablepath-library -p cablepath-gear -p cablepath-app-core`: all pass, incl. 4 new in `tests/device_library.rs`. clippy `-D warnings` clean on the three crates. VERIFIED.
UI crate and Tauri build, Windows, macOS: see PR notes, NOT RUN where not listed.

## Next
L2b: Library page (pick model, cards, lens; patch with adapter shown; sub-diagram tabs) and the Tauri commands. Keep style edits minimal for the reskin.
