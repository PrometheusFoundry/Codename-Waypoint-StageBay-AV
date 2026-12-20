# Software audit: QLab (Figure 53)

- **Status:** PROPOSED. Docs only. Date 2026-12-20. Author: research thread, group B.
- **Class (spec section 23):** B, external application integration for control and interchange; A only for StageBay's own cue model. StageBay does not recreate QLab and must not say it does.
- **Prior draft:** `/mnt/project-files/research-drafts-2026-12-20/qlab.md` (GIDEON thread). I reused its structure, re-read the manual, and corrected or relabelled what I could not confirm.
- **Companion work:** Flashback Player already has a QLab 5 parity analysis (`docs/qlab5-parity.md` in that repo, summarised in `docs/research/software-audits/flashback-player.md`). It was written from the same public manual. Link, do not repeat.
- **Feature rows:** `docs/research/feature-matrix/qlab.csv` (45 rows).

## Verification labels
Documentation verified (read in the public manual text this session), Not yet verified (known from a heading or from memory only), Source-code verified (not applicable: closed source), Behaviour observed and Hands-on tested (**none**: QLab is macOS only, this cloud container is Linux, no licence, no Mac).

## 1. Sources and access
| Source | What I read | Date |
|---|---|---|
| QLab 5 Reference Manual PDF, `qlab.app/docs/QLab_5_Reference_Manual.pdf`, "last updated on October 26, 2026 for QLab 5.6.4", about 41 k lines of extracted text | Table of contents, New in QLab 5, change log samples, System Recommendations, Features by License (text only, the check marks are graphics), Workspace Settings (backups, MIDI/MSC table), QLab Remote, OSC dictionary introduction, workspace message addressing, Network and MIDI patches | 2026-12-20 |
| `qlab.app` home page | Latest version string: **5.6.6, December 15, 2026**. So the manual I read is one point release behind the app. | 2026-12-20 |
| `manual.qlab.app` | Host allowed but the request returned no content from this container (curl status 000). Not used. | 2026-12-20 |
| QLab Terms of Use, EULA | **Not read.** Redistribution and reverse-engineering clauses are unknown. | n/a |

## 2. Interface (Documentation verified unless stated)
- A **workspace** holds cue lists; the main window is a cue list table plus an **Inspector** (ch. 2.1, 2.5 to 2.7). Cue carts are grids from 1 by 1 up to 15 by 15 (New in QLab 5).
- Per-category **audition outputs** (audio, video, MIDI, MTC, LTC, network, light) so a cue can be tried without touching live outputs (New in QLab 5, ch. 3.7).
- **Monitor windows** for every video input and output (ch. 3.6). **Workspace Status window** and **Timecode Status window** (ch. 4.1, 4.2). **Light Dashboard** (ch. 7.3).
- Keyboard shortcuts chapter (1.5) and Override Controls (shortcut shown as Shift-Command-O in the manual's shortcut table). Command and key lists were not transcribed.
- Design lesson for StageBay: one cue list model, one inspector, the same cue behaves identically from keyboard, OSC, MIDI or a cart. That is the property to copy, not the look.

## 3. Functional inventory
See the CSV. In short: cue types audio, mic, video, camera, text, light, network, MIDI, MIDI file, timecode, script, group (with playlist mode), and the flow cues Start, Stop, Pause, Load, Reset, Devamp, GoTo, Target, Arm, Disarm, Wait, Memo (manual chapters 5 to 10). Free base app; **Audio, Video and Lighting** licences unlock features. Free tier: 2 audio output channels; the Audio licence raises that to 128 (Features by License). Demo mode lasts 60 minutes and allows every licensed feature, with copying cues into a demo workspace disabled.

## 4. Technical architecture
- **Platform:** macOS only. "QLab 5 is a Mac-only program. It requires macOS Big Sur (macOS 11) or higher", native on Apple Silicon and Intel (ch. 1.3). Running it in a VM is "unpredictable" and unsupported by Figure 53. StageBay (Windows first) can therefore only talk to QLab over the network.
- **Language and engine:** not stated in the manual; NOT YET VERIFIED. No source is public.
- **Audio:** Core Audio devices, patches and audio maps; Audio Unit effects; Dante through Dante Virtual Soundcard or AVB (ch. 1.3, 5.5 to 5.7).
- **Video:** GPU rendered; Syphon and NDI 5 in New in QLab 5; Syphon outputs receive geometry and masks applied upstream (New in QLab 5).
- **Networking:** QLab itself always listens on port 53000 (UDP and TCP); a workspace can listen on another port, but port 53000 still works for application-level messages (ch. 9.1). OSC messages arriving on a port reach every open workspace listening there (ch. 9.1). Firewalls must allow 53000 and 53001 for QLab Remote (ch. 8.2). NDI uses mDNS TCP 5353 and TCP 5960 (ch. 6.6).
- **Concurrency, CPU, GPU, memory:** the manual describes what raises CPU load (number of running cues, video bitrate, effects, blend modes, AppleScript complexity). It does not describe internals.

## 5. Algorithms
Not documented. Observable behaviour only: GO fires the playhead cue; auto-continue and auto-follow chain cues; playlist groups advance and can crossfade. The OSC dictionary exposes cue properties, so behaviour can be tested from outside once a Mac is available. StageBay's cue engine must be validated independently with its own golden tests, never by assuming QLab's exact timing semantics (pre-wait, post-wait and continue edge cases were NOT re-read in this pass).

## 6. File formats
- Workspace documents use the extension **`.qlab5`**; backups use **`.qlab5backup`** (older ones `.qlab4backup`). Automatic backups are copies named "{workspace} (Backup {date_time})" in a "{workspace} backups" folder. QLab "never saves or changes your workspace file itself" when making backups. Autosave interval is 5 to 600 s (ch. 2.2). Media can be copied into a project folder so the whole folder moves between computers.
- **The internal format of `.qlab5` was not found in the manual and was not examined.** Do not assume it is text, JSON or a package. No import or export of QLab workspaces is promised. Interchange should go through OSC (live) or plain cue lists in CSV (for a human to rebuild), and only after a real file is inspected on a Mac. *Re-checked 2026-12-20 against the full manual text: the manual describes the extensions, backups and the AppleScript dictionary, but not the internal layout of `.qlab5`. Still Not yet verified.*

## 7. Integration and API
| Method | Facts (all Documentation verified) | StageBay use |
|---|---|---|
| OSC over UDP and TCP | Port 53000; UDP replies on 53001 by default, changeable with `/udpReplyPort`; TCP uses double-ended SLIP framing per OSC 1.1; plain text on UDP 53535 is parsed as OSC; addresses `/workspace/{id}/...`, `/cue/{number|selected|playhead|id}/...`; message permissions view, edit, control, query | Primary control path. Build against the dictionary only; do not invent addresses |
| OSC passcodes | Several passcodes per workspace, each with its own access permissions (New in QLab 5) | Support connect with passcode |
| MIDI and MSC in | Workspace maps MSC GO, GO cue, STOP, RESUME, LOAD and others; device id filter | Optional second path |
| MIDI, MIDI file, network and timecode cues out | QLab sends to MIDI devices, network patches, MTC and LTC | StageBay can be a source of MSC or timecode that QLab follows |
| Show Control Broadcast | QLab sends its own events via OSC and MSC (ch. 8.7) | Useful for confidence display in Live Mode |
| AppleScript | Mac-only dictionary (ch. 9.4) | Not usable from Windows |
| QLab Remote (iOS) and Stream Deck | Remote needs the same LAN and ports 53000 and 53001 (ch. 8.2) | Out of scope; Companion covers Stream Deck |
No REST, WebSocket or plug-in SDK was found in the manual contents read. NOT YET VERIFIED beyond that.

## 8. Workflows (reconstructed from the manual structure, not run)
1. Create a workspace (template optional), set audio and video devices in Workspace Settings.
2. Add cues, assign targets and levels in the Inspector, group them, set continue modes.
3. Patch audio outputs and video surfaces; check devices in the Workspace Status window.
4. Rehearse with audition and monitor windows; run from the playhead with GO.
5. Operate with OSC, MIDI, timecode or Remote; watch status windows.
For StageBay's Live Mode the same loop applies with one difference: the cue list is the project's own data (ADR-0009).

## 9. What QLab does poorly (opportunities)
Observed from the manual and licence structure, not from use.
- Mac only; a Windows or mixed-OS crew cannot share one workspace.
- Licence per feature set and per machine; the free tier is limited to 2 audio channels.
- Cue data lives in a workspace document, not in a project database shared with equipment, cable and signal-flow records. A cue cannot point at a StageBay piece of gear or a measured cable.
- Collaboration needs a primary Mac and the LAN; there is no offline merge.
- AppleScript, the richest scripting layer, is Mac only.
- No documented public file format (see section 6), so tools outside QLab cannot read shows reliably.

## 10. Licensing and legal
Proprietary, Figure 53 LLC. Manual text is copyrighted; this audit paraphrases and quotes only short phrases. The EULA and Terms of Use were not read. NDI, Dante and Audio Unit pieces carry their own third-party terms (Dante: see the Dante audit by the group C thread). No decompilation, no licence bypass and no copying of assets was done or is proposed.

## 11. Verification status of the main claims
| Claim | Label |
|---|---|
| macOS 11+ only, native on Apple Silicon and Intel | Documentation verified |
| OSC on 53000 UDP and TCP, replies 53001, SLIP framing, plain text 53535 | Documentation verified |
| Features by License: free 2 audio channels, Audio licence 128 | Documentation verified (text column order inferred from the table) |
| `.qlab5` and `.qlab5backup` extensions, backup rules | Documentation verified |
| Cart grid up to 15 by 15, playlist group mode | Documentation verified |
| Behaviour of pre-wait, post-wait, auto-follow edge cases | Not yet verified |
| Anything about a running QLab (latency, real OSC replies, MSC quirks) | Not yet verified: NO Mac, NO licence in this environment |

## 12. Next steps (proposals)
1. When a Mac with QLab (demo mode is enough) is available, record the OSC replies for `/version`, `/workspaces`, `/cue/selected/name` and a GO round trip, and store the captures as fixtures.
2. Read the Terms of Use and EULA before any interoperability tooling.
3. Decide whether StageBay needs QLab control at all or only Flashback control (Mubeen's call; the spec lists QLab as category B).
