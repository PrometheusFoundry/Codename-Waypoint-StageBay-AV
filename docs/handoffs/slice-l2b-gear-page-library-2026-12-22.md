# Slice L2b: library block in the Gear page

Owner: slice L thread. Date: 2026-12-22.

## Changes
- Place/patch/adapter/wire logic moved from `app-core::device_library` to `cablepath-library::gear_link` (the UI crate cannot use app-core). `app-core` no longer depends on `library`.
- Gear page: "Bibliothèque" block (model, one card select per slot, lens, id/name, add), patching goes through `gear_link::patch` (family and adapter rules), plus lists "Adaptateurs à prévoir" and "Sous-schémas" (VIDEO, NETWORK... with grouped wires). Style edits: none, existing classes only.
- No migration.

## Checks
`cargo test -p cablepath-library` (10 + 4), `cablepath-desktop-ui --test gear_ui` (5, one new SSR test) and `--test render` (103) pass; clippy `-D warnings` clean. VERIFIED (cloud, Linux).
NOT RUN: Tauri build, real window, Windows/macOS. Click-through of the new block is untested (SSR only).

## Next
Windows click-through; vendor models with datasheet sources; reskin by the UI thread.
