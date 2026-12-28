# Handoff: LED wall leftovers (2026-12-28)

- Done: templates drive label CSV and label sheet PDF, label pictures and logo, rigging tags, drawing revisions (engine in PR 374, page wiring in the follow-up PR). ledwall, export LED, app-core `led_project`, desktop-ui `ledwall_ui` and `i18n` tests passed after merging main. wasm32 check, clippy of the changed crates, a real window, printed labels and sample pictures: NOT RUN (clippy stopped on two older lints in `canvas.rs` and `comp_edit.rs`).
- Left: run those checks, make sample PDFs, update the ledwalltool parity matrix rows 17, 25 and 27.

## Storage & Cleanup Report

Disk free 60 GB before, 48 GB after (cloud `target/`, discarded with the container). Nothing removed; no cleanup needed.
