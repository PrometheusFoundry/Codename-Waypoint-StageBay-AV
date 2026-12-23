# Handoff: docs refresh to match main through PR #100

- **Owner:** GIDEON docs refresh (SCRIBE-style work; SCRIBE and DISPATCH have no definition files, so they did not take part).
- **Date:** 2026-12-20. **Served model:** `claude-sonnet-5-5` (the repo pins `claude-opus-5-5`; reported in `docs/model-registry.md`, awaiting project-owner review).
- **Base:** `main` at a815e6e (merge of PR #100).

## Scope
Bring the README (EN and FR), `docs/roadmap.md`, `docs/model-registry.md` and `docs/governance/skills.md` in line with what is merged. Documentation only; no code changed.

## Files changed
- `README.md`, `docs/readme/README.fr.md`: module table, feature table (new rows: archive, pull list, annotated DXF, DWG spike, signal flow, run of show, i18n, workspace shell, wider modules), migrations 1 to 15, 78 Tauri commands, ADRs 0001 to 0008, repo map (signalflow, timing), roadmap list, test line, Mac FAQ in FR brought in line with EN.
- `docs/roadmap.md`: new section 0 (status refresh, milestone table, post-plan work, merged PRs #38 to #100). Sections 1 to 7 left as the 2026-11-07 snapshot.
- `docs/model-registry.md`: DT-024 (ORACLE x3), DT-025 (CRITIC), served-model note.
- `docs/governance/skills.md`: refresh note.
- This handoff.

## Corrections of earlier claims
- The README listed `crates/showplayer` as a built legacy playback implementation writer. It is not in the workspace members, `crates/`, or `main`'s history on this branch (VERIFIED by listing and grep). Now "Planned".
- README said migrations 1 to 12, about 58 commands; main has 15 migrations (`MIGRATIONS` in `crates/project-store/src/lib.rs`) and 78 `#[tauri::command]` (grep count).
- Labels and backups rows were stronger than their handoffs; softened after CRITIC's review.

## Checks and outcomes
- `cargo test --workspace --exclude cablepath-desktop-tauri --locked` on a815e6e: **618 passed, 0 failed, 0 ignored** across 97 result lines, exit 0 (VERIFIED, cloud Linux). Not run: clippy, fmt, wasm build, Tauri crate, any Windows or macOS run.
- Local link check of README.md, README.fr.md and docs/roadmap.md: no broken relative links (VERIFIED).
- ORACLE x3 read the 104 handoffs in date ranges; GIDEON spot-checked crates, ADR files, migrations, command count and PR titles against the repo. Per-handoff test counts and labels are quotations, not re-runs (PARTIALLY VERIFIED).
- CRITIC (read-only) reviewed the diff: 6 findings, 5 applied, 1 outside scope (a formatting slip near migrations 14 and 15 in `crates/project-store/src/lib.rs`; run `cargo fmt` to confirm, NOT RUN).

## Agents and skills actually used
ORACLE (3 runs), CRITIC (1 run), GIDEON as orchestrator. Not used: FORGE, SCRIBE, DISPATCH, ATLAS, SHERLOCK, SENTINEL, AEGIS, VECTOR, PHOENIX. Skill invoked: `superpowers:verification-before-completion`. No external knowledge-base or model-provider integrations use.

## Known issues
- PRs #42, #54, #56 to #58, #61, #91 are absent from merge history and were not checked on GitHub (API access to the renamed repo failed through the proxy): UNVERIFIED.
- `docs/roadmap.md` rows 1 to 7 are still the old snapshot; section 0 supersedes them.
- Real-client acceptance (B1), ADR-0001 approval, macOS and Windows runs of the newest stages stay open.

## Exact next step
the project owner reviews the draft PR, decides whether to accept the Sonnet-served session for docs, and answers section 5 of `docs/roadmap/master-spec-2026-12-20.md`.
