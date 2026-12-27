# ADR-0018: Live Operations panel

- Status: PROPOSED (design only, nothing built). Direction chosen by Mubeen,
  2026-12-26/27: a panel inside StageBay, ideas only from other products (no
  copied code), slides + speaker remote and lower thirds both, plus a stills
  (PNG) section.
- Date: 2026-12-27.

## Context
StageBay already plans the system (drawings, gear, patch, LED wall, racks)
and already runs shows in part (Cues, Media Server, Live Mode). It lacks
slides, speaker control, lower thirds, stills with alpha, and control coming
in from outside. The aim is one connected lifecycle: engineer and prepare in
StageBay, operate from the same project.

Reference reviewed: myPresenter (GPL-3.0-only). Its code is **not** used and
not linked. Only documented behaviour and public protocols guide us. See
`docs/third-party/` and `THIRD-PARTY-NOTICES.md`.

## Decision
1. **One panel group, `Live Operations`,** inside the existing shell (Space
   `ShowControl` first). No second window shell, no second cue list.
2. **One cue list.** Slides, graphics and stills become new cue kinds in
   `showctl` (like `media` and `control`). Preview and live stay separate
   states; nothing fires from preparation screens.
3. **Project data is the source.** Outputs, displays and gear come from the
   show file (LED wall, gear, patch). Live Operations only adds run data:
   outputs map, slide sets, graphic templates, speaker records.
4. **Crates stay pure and split:** `liveops-core` (project context,
   preflight rules, run state), `slides`, `graphics`, `remote` (LAN only).
   UI in `apps/desktop-ui`, using the keymap registry for shortcuts.
5. **Persistence:** new tables take the next free migration (46+, after
   ADR-0017's 45), added to the show-file record kinds and to the
   project-store test DROP lists.
6. **Offline, no account, no telemetry.** The speaker remote is a small local
   web page on the LAN (code or QR), switched OFF at every start.
7. **Honest states.** No fake "connected" integration or output. NDI, SDI and
   PowerPoint are targets until implemented and tested.

## Phases
0 this ADR. 1 Overview and preflight (missing files, outputs present,
network switches OFF, next cue). 2 Slides (PDF to images, thumbnails,
notes, `slide` cue). 3 Lower thirds, title cards and a Stills section
(PNG with alpha). 4 Speaker remote. 5 Inbound OSC/MIDI and a Companion
module. 6 NDI or key/fill after licence review. 7 Multi-room.

## Status of phases
Phase 1 (preflight) and phase 3 (lower thirds and stills, `docs/handoffs/claude-liveops-phase3-2026-12-27.md`)
are built. Phase 3 took migration 46 and reserved the cue kind `slide` in it for phase 2.

## Consequences
Existing projects and cue lists are unchanged (no rows, no new kinds until
used). Each phase ships alone with tests, a screenshot of every panel and a
Windows run. PowerPoint stays UNVERIFIED until a converter is tested.

## Not decided
Output window technology for several displays beyond the current player
outputs; NDI licence route; whether the slide set lives in the show file or
beside it (size).
