# flashback-player

Owner: GIDEON audit thread. Date: 2026-12-22. Status: PROPOSED. Docs only.
Upstream: `ahmedibnmubeen-ops/flashback-player`, Mubeen's own private Electron app.
**NOT CLONED in this audit.** The repository is private and outside this session's repository scope (the clone asked for credentials and failed). Everything below comes from documents already in this repository, so it is **VERIFIED** only as far as those documents are.

## Where the work is
- Audit: `docs/research/software-audits/flashback-player.md` (source read at `db654a7`, v1.3.0).
- Parity matrix: `docs/design/flashback-parity-matrix-2026-12-20.md`, updated 2026-12-22 for ADR-0012.
- Decision: `docs/decisions/ADR-0012-flashback-inside-stagebay.md` (supersedes the playback half of ADR-0009): Flashback's own screens and engine run inside StageBay on the Media Server page; `crates/showplayer` replaces its Electron main process.
- Status: first slice in draft PR 183; Windows, macOS, projector, sound card and MIDI are NOT RUN.

## Licence
`UNLICENSED` per the earlier audit (it is the owner's own work). FFmpeg build licence is unchecked there and must be settled before an installer ships.

## Decision
Already in progress as native hosting. This audit adds one constraint from the other repos: GStreamer and OBS are **not** replacements for the Flashback engine, and Companion is the way to reach it from outside (OSC and HTTP), as the roadmap already says. Open item carried over: StageBay's Cues page and Flashback's cue list are two lists.
