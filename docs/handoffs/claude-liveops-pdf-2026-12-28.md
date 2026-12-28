# Handoff: PDF slides (ADR-0018 phase 2, follow-up)

- Owner: Claude (project thread "Build live checks and slides")
- Date: 2026-12-28
- Scope: import a PDF as slide cues, offline, with no outside program.

## Files changed
- `crates/app-core/src/pdf_slides.rs` (new), `tests/pdf_slides.rs` (new), `Cargo.toml`, `lib.rs`
- `apps/desktop-tauri/src-tauri/src/lib.rs`: `ws_slide_pdf`, picker kind `slides-pdf`
- `apps/desktop-ui`: `slides_ui.rs`, `api.rs`, `i18n_en.rs`, `tests/slides_ui.rs`
- `THIRD-PARTY-NOTICES.md`, `docs/third-party/hayro-data-NOTICES.txt`, `Cargo.lock`

## Decisions
- Renderer: `hayro` 0.10 (Apache-2.0 OR MIT, pure Rust, offline, fonts and character maps built in).
- Pages are drawn to fit 1920x1080 on white, into `<project>/slides/<name>-<8 hex>/page-NNN.png`, with `original.pdf` beside them. An import never overwrites an earlier one.
- Limits: 200 MB per PDF, 500 pages. A failed import removes only the folder it made.
- The cues reuse the folder-import path, so notes, the speaker remote and file checks work unchanged. No migration.

## Checks
- `cargo test -p cablepath-app-core -p cablepath-desktop-ui`: exit 0 (110 ok groups). VERIFIED.
- `cargo check -p cablepath-desktop-tauri` (Linux) and the wasm32 UI check with `tauri`: passed. VERIFIED.
- A synthetic page with text and a box was drawn and looked at. VERIFIED.
- NOT RUN: Windows, the panel in the running app, a slide on a real output, a real exported presentation (only synthetic PDFs), page-count and size limits at their edges.

## Known issues
- Fonts not embedded in a PDF are substituted, so a page can look different.
- Cue file paths are absolute, like other media: moving the project folder breaks them.
- Removing slide cues leaves their pictures on disk.
- The installer does not yet ship the BSD notices for the built-in fonts and character maps.
- No progress bar during a long import. Password-protected PDFs are refused.

## PowerPoint (added the same day)
Mubeen chose the installed PowerPoint. `app-core/src/pptx_slides.rs` runs `pptx_export.ps1` with Windows PowerShell; the command is now `ws_slide_document` for both kinds.

- Visible slides become pictures (fit to 1920x1080) and speaker notes come along; notes over the limit are cut with an ellipsis. Hidden slides are skipped.
- Macros disabled, deck opened read-only with no window, paths passed as environment variables. PowerPoint is quit only if nothing else is open. Stops after 10 minutes without an answer.
- Checks: Rust tests with a stand-in export; the script run under PowerShell 7 against a fake PowerPoint object (hidden slide skipped, limit refused). VERIFIED for that only.
- NOT RUN: any real PowerPoint, Windows PowerShell 5.1, Windows. PowerShell execution rules or antivirus on a managed PC could block it.
- Known: a password-protected deck may leave PowerPoint waiting on a dialog until the timeout.

## Remaining and next step
Try one real deck on the Windows PC (the next step).

## Storage & Cleanup Report
- Disk before this work: 45 GB free. After the build: 37 GB free, `target/` 21 GB (over the 5 GB and 10 GB flags).
- Storage recovered: `cargo clean` run after the push because `target/` was over the flags; see the PR thread for the figure. Sources untouched.
- Remaining oversized directories: none expected after the clean.
- Skipped: nothing. A scratch picture folder stays outside the repository.

PowerPoint PR: left to do = one real deck on a Windows PC with PowerPoint; ship the hayro BSD notices in the installer.
`target/` cleaned with `cargo clean` after the push; sources untouched.
