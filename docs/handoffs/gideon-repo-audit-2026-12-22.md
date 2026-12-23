# Handoff: twelve-repository audit

Owner: GIDEON (repo audit, Sonnet 5.5). Date: 2026-12-22. Status: PROPOSED, AWAITING USER APPROVAL.

- **Scope:** research only. Audit of 12 external repositories for StageBay integration. No `src`, no crate, no migration touched.
- **Files changed:** `docs/research/repo-audit/` (README index plus 12 files), this handoff.
- **Decisions proposed:** GDTF and MVR as native Rust adapters (both MIT); Companion as first external control target; QLC+ is Apache-2.0 (not GPL); OBS, olad, Blender DMX external only; SoundDocs (AGPL) and audio-draw (no licence file) ideas only; GStreamer parked.
- **Checks:** licences read from each clone's licence files (VERIFIED). Nothing built or run. Agents and models: no subagents were used; no external model-provider call; model registry unchanged.
- **Skills used:** none of the listed project skills applied to a docs-only audit; `verify` is not applicable until code exists.
- **Known limits:** structural survey, not line-by-line; legacy playback-related files require a separate product-scope review; obs-websocket is an empty submodule in the clone; crates.io `gdtf` licence not verified.
- **Next step:** the project owner answers the five questions in `docs/research/repo-audit/README.md` section 8; then open the GDTF/MVR ADR and a first import slice.
