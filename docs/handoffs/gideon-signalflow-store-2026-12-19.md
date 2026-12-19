# Handoff: Signal flow storage — 2026-12-19
Migration 14 (append only) adds `signal_devices`, `signal_links`, `signal_limits` (limit > 0 µm). `ProjectStore::save_signal_flow` replaces the whole set in one transaction; `load_signal_flow` returns it in saved order (`SignalFlowRecord`, plain tuples, no dependency on the signalflow crate). Test `tests/signal.rs`: round trip across reopen, whole replacement, failed save rolls back. All project-store tests pass; clippy clean. A project made before this migrates by the normal ordered path.
NOT DONE: app-core command, UI, Validation findings.
Next: app-core `signal_findings()` joining stored links, takeoff lengths and limits via `cablepath-signalflow`, then show in Validation.
