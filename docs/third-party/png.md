# png (Rust crate)

- Purpose: writes the Comp & Mask "Mask PNG" export (8-bit grey + alpha, lossless) in `cablepath-app-core`.
- Licence: MIT OR Apache-2.0. Already in `Cargo.lock` through Tauri, so no new download.
- Offline: yes, pure Rust, no network.
- Maintenance cost: low; a single encoder call in `workspace.rs` (`export_comp`).
