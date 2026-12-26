# Project intake from dropped files (ADR-0016), 2026-12-26

Owner: GIDEON (orchestrator). Scope: drop pull sheets, plans and other documents on a project;
review what was found; fill the equipment, Cable Path, video, projection and audio pages.

## What works now
- Three drop areas on the Projects page (click also opens the file dialog).
- An equipment list (PDF with text, Excel, CSV) gives one device per unit in Equipment and patch,
  with the library model and its ports when the name matches one.
- A DWG or DXF opens in Cable Path. A cable sheet fills the planned lines only when there are
  none yet; otherwise it goes to the existing line by line review.
- Projection screens and projectors give the screens of Video & LED and the setups of Rigging and
  optics, with the lens and image width when the sheet has exactly one. The throw distance is never
  guessed: the setup shows as unresolved. LED tiles give a wall once columns and rows are typed.
- Microphones name the console channels when the project has no saved strips.
- Nothing is written before "Apply", which makes a backup first. Applying again adds only what
  is new.

## Decisions
ADR-0016 (PROPOSED, awaiting the project owner). Migration 44 `intake_project`.

## How it was made
GIDEON planned, wrote the reader (`crates/intake`) and verified. FORGE (Sonnet, two agents) built the
core and the page. CRITIC (Sonnet) reviewed in four rounds. ORACLE (Haiku) checked texts and documents.
See `docs/model-registry.md` DT-026 to DT-029 and the four other `*intake*2026-12-26.md` handoffs.
SpannerCG: not available in the cloud session; plain source reading instead.
Skills: using-superpowers, brainstorming, test-driven-development (guidance).

## Checks (Linux, cloud)
| Check | Status |
|---|---|
| Tests: project-store, app-core, app-dto, intake, pullsheet | VERIFIED, 643 passed |
| Tests: desktop-ui | VERIFIED, 450 passed; the four affected suites re-run after the last wording change |
| Clippy `-D warnings` on the touched crates and the Tauri crate | VERIFIED |
| wasm32 release build | VERIFIED |
| Page against the real core in Chromium, synthetic show: drop, review, apply, drop again | VERIFIED |
| A real rental pull sheet PDF | NOT RUN: none available |
| Tauri window, native dialog, drag from Explorer or Finder, Windows, macOS | NOT RUN |

## Known limits
- Reading a large file holds the project lock, so other actions wait.
- `.xlsb` has no fixture. Scanned PDFs are kept as documents with a note.
- The existing pull sheet review does not use the new workbook size check.
- When two dropped lists name the same product, quantities are summed and marked "in several files".
- Older defect seen, not fixed: the Audio page may keep the previous project's console when the
  project opened next has no saved strips (`apps/desktop-ui/src/audio_ui.rs`, `KEPT`).

## Next step
Try it on Windows with a real pull sheet PDF, kept out of git, and correct the word rules from it.

## Storage & Cleanup Report
- Disk space before session: 60 GB available. After: 47G.
- Build artifacts removed: a second target folder of the orchestrator in /tmp, large test executables.
- Remaining oversized directories: `target/` 11G (flag: 5 GB for one directory).
- Skipped: `cargo clean`, not justified. An empty `/t.py` made by an agent stays in the container.
- Disk space after session: 47G available.
- Recommended: none, the container is temporary.
