# Handoff: vanishing app, SVG overflow, French banner (2026-12-26)

Owner: Claude (thread session). Branch `claude/project-thread-4wgbtn`. Skills used: systematic-debugging (method only, no skill call), verify (checks below). No sub-agents.

## Scope
1. The desktop app vanished twice on the Windows PC (after importing the 85 MB OneYoung DWG, and after a trace on it) with no event-log entry.
2. Diagram SVG export: long device names overflowed their boxes.
3. The "... existe déjà" Create Project banner showed in French in the English UI.

## Findings: vanishing app
- VERIFIED (cloud, synthetic): an 88 MB DWG of 5,000,000 invented lines reaches 5.4 GB peak memory after DWG to DXF conversion and 12.6 GB after the DXF parse (release build, `crates/cad/examples/probe.rs`). The earlier real-file measurement was 3.5 GB peak for the 85 MB OneYoung DWG. A PC with AutoCAD and Brave open can be out of memory; the system then ends the process with no message and no log.
- VERIFIED: a release build has no console and the host had no panic hook, so a panic also left no trace.
- NOT reproduced: stack overflow. The same read on a 512 KB-stack thread passed on a flat drawing (deeply nested real drawings untested).
- UNVERIFIED: that memory is the actual cause on the PC. The log added here will tell on the next occurrence.

## Changes
- `crates/app-core/src/diag.rs`: panic hook writes `stagebay-crash.log` (place, thread, backtrace, running jobs, free memory); `Activity` marker file `stagebay-activity.txt` while a drawing is read; next start logs "previous session ended during a job". Folder: `%LOCALAPPDATA%\com.cablepath.av\logs`.
- `crates/app-core/src/memory.rs`: refuses to read a DWG when free memory is below 50 times its size (min 512 MB), with a visible message (translated in English). Linux probe in core; Windows probe in the Tauri host (`GlobalMemoryStatusEx`).
- Guard and marker on: open DXF/DWG, workspace drawing read, plan view build.
- `crates/cad/src/dwg.rs`: no more copy of the DWG bytes before reading.
- `crates/cad/examples/synth_big_dwg.rs`: synthetic large DWG generator; `probe.rs` prints peak memory and can run on a small-stack thread (`STACK_KB`).
- Banner: store refusals ("existe déjà", "aucun projet à", not a project, missing folder) added to `app-dto` i18n templates; the toolbar error goes through `tr_msg`.
- SVG: `crates/library/src/svg.rs` wraps a device name to two lines of at most 19 characters, ellipsis if longer, full name in `<title>`.

## Checks
- PASS: app-core lib (14) and `diag_panic`, library (27+), desktop-ui `i18n` and `i18n_msg`, `cargo check -p cablepath-desktop-tauri` on Linux.
- NOT RUN: Windows build of the new `free_memory` code (windows-sys names checked against the crate source only); real-window check; PDF diagram export unchanged; full workspace tests; clippy on all targets (fails on existing code in `crates/ledwall`, not touched).
- The guard threshold (50x) is a measured estimate; a real PC retest with the 85 MB drawing is needed.

## Remaining / next step
- Ask Mubeen to run the OneYoung DWG on the PC with free memory shown; if the app still vanishes, read `%LOCALAPPDATA%\com.cablepath.av\logs\stagebay-crash.log`.
- Larger fix, not started: read the DWG straight into the plan without the 700 MB DXF round trip.

## Storage & Cleanup Report
- Disk space before session: NOT RUN (not measured at start). After: 49 GB free.
- Storage recovered: none; build artifacts in `target/` kept for rebuilds (cloud session, no cleanup needed). Synthetic DWGs written to the scratch folder only, never to git.
- Remaining oversized directories: `target/` is 10 GB in this cloud container (flag level for total build artifacts); left in place, disk after session 49 GB free of 252 GB.
