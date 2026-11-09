# Handoff: README rewrite

- **Task:** Make the GitHub README detailed and fun to read (style reference: github.com/ChiefGyk3D)
- **Owner / date:** GIDEON (cloud project thread), 2026-11-09
- **Status:** PARTIALLY VERIFIED. Content checked against code and handoffs; GitHub rendering (badges, Mermaid, tables) not previewed before the PR.

## Scope and files changed
- `README.md`: full rewrite. Badges, worked length breakdown, screenshots, features table with honest status labels, Mermaid architecture (built / in review / planned), rules, status, roadmap summary, build steps, repo map, FAQ.
- `docs/screens/ui-resolved.png`, `docs/screens/ui-unresolved.png`: screenshots of the Leptos screen on synthetic fixtures (copied from project files, no client data).

## Verification
- `cargo test --workspace` on this branch (based on main 108830f): 34 tests pass (domain 24 golden + 3 unit, app-dto 3, desktop-ui 4). VERIFIED.
- Test counts, rule kinds, catalogue revision, R-001 numbers checked against `crates/domain/src/lib.rs`, the screenshots and `docs/roadmap.md` (PR #2 branch). VERIFIED.
- `trunk build` and the spike commands are quoted from handoffs, not re-run here. NOT RUN.

## Decisions / known issues
- Based on `main`. PR #1 also edits README.md, so whichever merges second needs a small conflict resolution. The README mentions the Tauri shell as "in review (PR #1)" and the roadmap as "in review (PR #2)" without linking files that aren't on main yet.
- No skills beyond the built-in tools were used; `verify` guidance followed manually (tests run, claims checked).

## Next step
Mubeen reviews the PR on GitHub (rendered view). After PR #1 and #2 merge, link `docs/roadmap.md` and the Tauri build steps directly.
