# Software audit: Ableton Live (and Ableton Link)

- **Status:** PROPOSED. Docs only. Date 2026-12-20. Author: research thread, group B.
- **Class (spec section 23):** the spec asks for audio playback and synchronisation. Native StageBay work (A) is a **session/clip launch and Follow Action model** inside Show Control and Playback. Live itself would be an external application (B) reached through MIDI, MIDI clock or MTC, and Ableton **Link** for tempo and phase. Link is also a possible **library** (C-like), but its licence needs a decision first (section 10).
- **Feature rows:** `docs/research/feature-matrix/ableton-live.csv` (26 rows).

## Verification labels
Documentation verified = read in the public Live 12 reference manual on `ableton.com` or in the Link repository README and LICENSE this session. Not yet verified = named but not read. Source-code verified: **only** the Link README and LICENSE text were read, not Link's code. Behaviour observed and Hands-on tested: **none** (no Live licence, no audio hardware, no second Link peer in this container).

## 1. Sources actually read
| Source | Chapters or files |
|---|---|
| Live 12 Reference Manual, `ableton.com/en/manual/` | Welcome (table of contents); Session View (ch. 7); Launching Clips (ch. 17: launch modes, legato, quantization, Follow Actions); Synchronizing with Link, Tempo Follower, and MIDI (ch. 38); MIDI and Key Remote Control (ch. 35); Managing Files and Sets (ch. 5); Audio Clips, Tempo and Warping (fetched, not read in detail) |
| `ableton.com/en/live/`, `/live/max-for-live/`, `/live/compare-editions/` | Product pages |
| `github.com/Ableton/link` (README, LICENSE via raw.githubusercontent.com) | Licence and integration notes |
Pages that returned little or nothing: `help.ableton.com` landing (a few characters), `ableton.com/en/link/` (read, short). Prices and the Live 13 pre-order text on the product pages were seen but are not recorded.

## 2. Interface (Documentation verified)
- **Session View** is a grid: tracks are columns, **scenes** are rows; a scene launch button fires every clip in the row; "Select Next Scene on Launch" lets a performer step scenes top to bottom (7.2).
- **Clip View** holds loop and launch settings; the Launch Mode chooser offers Trigger, Gate, Toggle and Repeat (17.2); Legato mode takes over the previous clip's play position so loops switch in sync (17.3); Clip Quantization chooser with Global option and keyboard shortcuts (17.4).
- **Follow Actions** on clips and scenes with two actions A and B and percentage chances; ten action types listed; clips and scenes with Follow Actions show striped launch buttons; a global enable button (17.7).
- **MIDI Map Mode** highlights assignable controls in blue; send a message to bind it; Session View slots obey their launch mode on Note On and Off (35.2).
- Up to **six** natively supported control surfaces at once; manual setup for others (35.1).
- Design lessons for StageBay: one launch model (quantised, legato, follow) used by keyboard, MIDI and controllers; visible state on every control (stripes for Follow Action, a progress bar for Link waiting).

## 3. Functional inventory
See the CSV. Relevant to show work: scenes with their own tempo and time signature; launch quantization and nudge; Follow Actions with chance; Link tempo and phase sync with optional start and stop sync; Link Audio between peers; Tempo Follower; MIDI Clock and MIDI Timecode input and clock output; MIDI mapping; Max for Live; Projects with Collect and Save, packs.
Live is a music production tool. Most of its audio engine, instruments and effects are outside StageBay's scope. The valuable parts are the launch and sync models.

## 4. Technical architecture
Not published in the pages read: language, audio engine, threading. NOT YET VERIFIED. Known from the manual: audio clips follow the Set tempo through warping (chapter exists, details not read); Live sends and receives MIDI Clock; external sync and Tempo Follower are mutually exclusive (38.2). Link is a **header-only C++ library** (Link README), built with CMake, using `asio-standalone` as a submodule; applications on a local network "discover each other automatically and form a musical session".

## 5. Algorithms
- **Link:** session of peers sharing a timeline of beat, tempo and phase. "The first participant to join a Link session sets the initial tempo"; any peer can change tempo; if several change it at once, "the tempo will be set by the last participant" (manual 38.1.2). The exact clock-sync algorithm is in the Link repository and the Link test plan; neither was read. A StageBay implementation, if ever needed, must be tested against the Link Test Plan the README references, not against assumptions.
- **Follow Actions:** probabilistic choice between actions A and B by percentage, linked to clip length or a set time, executed on the group of clips in the same track; global quantization is bypassed by Follow Actions but clip quantization is not (17.7). A StageBay Follow Action model needs deterministic seeding for repeatable rehearsal (a StageBay requirement, not Live's behaviour).
- **Launch quantization:** onset correction to a musical grid. StageBay's cue GO has no musical grid today; this only applies if beats and bars are introduced.

## 6. File formats
- **Live Set** (`.als`, as shown in the manual's example) lives inside a **Project folder** that also holds a Samples folder; Sets reference samples unless collected ("Collect and Save" in the File Manager). Live Clips are separate presets on disk; sample analysis stores defaults in a separate analysis file (`.asd`) (manual ch. 5).
- **Pack** (`.alp`) is a Project bundled with lossless compression; unpacking restores the whole folder (manual ch. 5, File Manager).
- The internal structure of `.als` was **not** found in the manual and was not opened. Do not assume it is compressed XML or any other structure without inspecting a real file.
- Interchange suggestion: do not read `.als`. Exchange tempo and scene order as a small CSV or via Link and MIDI if a real need appears.

## 7. Integration and API
| Interface | Facts | StageBay use |
|---|---|---|
| Ableton Link | Built into all Ableton products and a growing number of third-party apps (manual); wired or wireless LAN; peers join or leave without disrupting the session; optional Start Stop Sync; Link Audio streams audio between peers | Tempo and phase for Timing/sync; Live Mode could show the Link tempo |
| MIDI Clock and MIDI Timecode | Live can follow or send MIDI Clock; MTC supported as input sync type per port (38.3) | Simple timing bridge without Link |
| MIDI mapping and control surfaces | Map Mode, up to six control surfaces, Push 1 to 3 | Hardware control |
| Max for Live | Platform to build devices; vendor page says Live can control physical objects "using Arduino, OSC and other technologies"; included with the top edition | Possible OSC bridge; needs the top edition |
| Live Object Model, remote scripts, OSC server | **Not found** in the pages read | NOT YET VERIFIED; do not rely on them |
No REST, WebSocket or built-in OSC server was documented in the pages read.

## 8. Workflows (reconstructed, not run)
1. Create a Set in a Project; import audio; warp clips to the Set tempo.
2. Arrange clips in scenes; set launch mode, quantization, Follow Actions.
3. Map a controller; test it.
4. Turn on Link (and Start Stop Sync) to follow a lighting or video machine; or send MIDI Clock.
5. Perform; Collect and Save before moving the Project to another computer.

## 9. What it does poorly for AV show work (opportunities)
Observations from the documentation, not from use.
- Built for musicians: scenes and bars, not cue numbers, notes and durations a stage manager reads.
- Show data is a Set file, not shared with equipment, cable or routing records.
- Link carries tempo, beat and phase but not cue state or show position beyond optional start and stop and arrangement position.
- Cross-vendor control needs MIDI or Max for Live; no documented OSC server in the manual pages read.
- Licence per edition; the useful bridge (Max for Live) is only in the highest edition.

## 10. Licensing and legal
- **Live:** proprietary, Ableton AG. EULA not read.
- **Link:** dual licensed **GPLv2 or later and a proprietary licence** (README: "If you would like to incorporate Link into a proprietary software application, please contact link-devs@ableton.com"; LICENSE: GNU General Public License version 2 or any later version). Using the Link source in StageBay would bind StageBay to GPL terms unless Ableton grants a proprietary licence. StageBay's own licence is not stated in the files read for this audit, so the decision belongs to Mubeen. Until decided, do **not** copy or link Link code. Listening to a Link session from another app (for example through Companion or Max for Live) avoids the question.
- The same constraint was noted for `FedyaLight/align` (GPL-3.0) in `docs/design/integration-plan-2026-12-19.md`.

## 11. Verification summary
| Claim | Label |
|---|---|
| Launch modes, legato, quantization, Follow Actions | Documentation verified |
| Link behaviour (peers, tempo setting, start stop sync, Link Audio) | Documentation verified |
| MIDI Clock and MTC sync support, six control surfaces | Documentation verified |
| Link licence (GPLv2+ and proprietary) | Documentation verified (README and LICENSE only; code not read) |
| `.als` internal structure, Live Object Model, OSC options, algorithm of Link | Not yet verified |
| Anything about a running Live or a real Link session | Not yet verified |

## 12. Next steps (proposals)
1. Mubeen decides StageBay's licence stance, then whether Link may be embedded or only observed.
2. Read the Link Test Plan and the Link FAQ if sync is pursued.
3. Check the Max for Live OSC route on a licensed machine if a Live bridge is wanted.
