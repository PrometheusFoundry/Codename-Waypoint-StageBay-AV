# Software audit: PlaybackPro and PlaybackPro Plus X (DT Videolabs)

- **Status:** PROPOSED. Docs only. Date 2026-12-20. Author: research thread, group B.
- **Class (spec section 23):** A for the ideas (Preview/Program playback model, run list). B only if StageBay ever controls a PlaybackPro Plus X machine over TCP or UDP; the command set is now documented from the Plus X guide (section 13) but is untested.
- **Feature rows:** `docs/research/feature-matrix/playbackpro.csv` (33 rows).
- **Relationship to Flashback Player:** both are nonlinear playlist/cue players for live events. Flashback is the product StageBay actually integrates (ADR-0009); PlaybackPro is a reference for operator ergonomics. See `docs/research/software-audits/flashback-player.md`.

## Verification labels
Documentation verified = read on `dtvideolabs.com` or in the public PlaybackPro 2.4 User Guide PDF this session. Not yet verified = not read. Source-code verified, Behaviour observed, Hands-on tested: **none**. The app is macOS only and closed source; this container is Linux.

## 1. Sources actually read
| Source | Notes |
|---|---|
| `dtvideolabs.com/playbackpro/`, `/playbackpro-plus-3/` (PlaybackPro Plus X), `/faq/`, `/license-info/`, `/playbackpro-playbackpro-plus-controllers/` | Product pages, FAQ, licensing, controllers. The home page names PlaybackPro, PlaybackPro Plus X, InstaCue, SpeakerTimerPro and controllers. |
| **PlaybackPro 2.4 User Guide** PDF (`/resources/PlaybackProUserGuide.pdf`, 16 pages) | Read in full text. It describes version 2.4 (the older 32-bit line), not Plus X. |
| PlaybackPro Plus X User Guide | Read 2026-12-20 as the online HTML edition at `dtvideolabs.com/user-guide-playbackproplus-x` (guide for 4.0+). The PDF was not downloaded. See section 13. |
| System Recommendations, PreFlight, Downloads, Versions pages | Only the recommendations text embedded in the product pages. |
| Price and terms | Not recorded. |
Version note: PlaybackPro 2.4.0 targets macOS 10.10 to 10.14.6 (Mojave). Plus X 4.0.11 targets macOS Catalina (10.15) up to the release the site calls "Golden Gate (27.x)". Do not mix the two when quoting features.

## 2. Interface (User Guide 2.4, Documentation verified)
- Layout: Playlist, Clip Settings, Navigation Controls, **Preview**, **Program**, **Show Controls**.
- **Preview / Program paradigm** like a production switcher. Preview (always blue) is what plays next and is where in/out points, levels, fades and geometry are set. Program (always red) shows exactly what goes to the output. **Take** moves Preview to Program; when a Program clip ends, Preview rolls through automatically.
- Counters over the monitors: green elapsed from the In point, red remaining to the Out point.
- Playlist columns: number (free text, does not affect order), Title, Comment, Section, TRT, Link, Delay, Loop. A grey title means the file is offline; **Locate** re-points it if the name matches.
- Keyboard-first operation: Return = Take, Esc = End All, Option-D toggle Delay, Option-L Loop Temp, Option-1/2/3 Goto 10/20/30, Option-Space toggle play (User Guide, keyboard section). The 12-key UC12 and 40-key UC40 controllers mirror these; DT18 drives up to four machines (Controllers page, FAQ).
- Design value for StageBay: a separate Preview lane makes the operator's next action visible and editable before it airs. Live Mode today shows only the running cue and countdown; a preview of the next cue's settings is a gap worth a design note.

## 3. Functional inventory
See the CSV. Core (all Documentation verified): nonlinear playback, clip ordering, resolution and frame-rate agnostic, automatic output resolution and aspect ratio, sizing, stretching and cropping, per-clip gain, black level, saturation, gamma and volume, in/out markers, fade in and out (plus "each" fades when looping), loop per clip or whole playlist via Link, elapsed and remaining counters, slate image, Goto 10/20/30. **Plus X adds**: a mixer for crossfades and direct cuts, still images, freeze on last frame, remote control over Ethernet (DT18 controller, TCP or UDP commands, SimpleSync), HEVC support, 64-bit code. Still images have **no duration setting** (FAQ).
Not provided: timecode playback (FAQ: "doesn't currently handle timecode directly"), SDI output cards (UltraStudio, T-Tap, Kona and similar are not compatible), a Windows version ("Not at this time", FAQ).

## 4. Technical architecture
- macOS only, built on Apple's media frameworks ("Utilizing the best in Apple video technology"; Plus X "fully modernized 64bit Apple media engine"). Audio is handled by macOS; multichannel routing uses Audio MIDI Setup (User Guide, FAQ).
- GPU does per-pixel work for transitions, geometry and levels (FAQ explains why video I/O cards are not supported).
- Hardware guidance, Plus X (product page): HD with Apple Silicon M1 or better or Intel dual-core i3, 8 GB RAM, internal SSD; UHD with quad-core i5, GPU with 1 GB. Recommended codecs: HEVC 15 to 30 Mbps, ProRes 422, H.264 15 to 30 Mbps in `.mov` or `.mp4`. Apple Fusion drives not recommended.
- Language, threading and internals: not published. NOT YET VERIFIED.

## 5. Algorithms
Not published. Observable behaviour from the guide: Preview-to-Program roll-through, delay of 0.25 to 5 s of black between clips, fade interactions with loops (First iteration fades in, last fades out, optional fades on each pass), de-interlacing of ProRes automatically but not H.264 or H.265 (FAQ). StageBay's own playback model must be validated by its own timing tests against Flashback, not by assuming PlaybackPro's exact behaviour.

## 6. File formats
- Show files ("runlists", saved with Save Show) exist and **the format is not documented in anything read**. Clips are references to media, never copies (User Guide). Playlists print to paper or PDF from the File menu.
- Media: the guide names compatible audio codecs AAC, AIFF/AIFC, MP3 and WAV; recommended video as listed above.
- No import or export of PlaybackPro runlists should be promised. A CSV from the printed playlist is the safe human-readable interchange; the Title, Comment, Section and TRT fields map to StageBay cue name, notes, group and duration.

## 7. Integration and API
- **Plus X only:** remote control over Ethernet using TCP or UDP commands, the DT18 Multi-System Controller, or the free SimpleSync utility. The product page says "a complete list of commands is available in the PlaybackPro Plus X User Guide". The guide was read in the follow-up pass; see section 13 for the commands.
- Base PlaybackPro 2.4: no network control in the guide read; controllers are USB.
- No MIDI, OSC, REST or scripting interface is mentioned in anything read.

## 8. Workflows (reconstructed, not run)
1. Install and activate (USB Enabler Key or Internet Activation), run PreFlight settings for the macOS version.
2. Drag clips into the playlist, set titles and comments, mark In, Out and slate.
3. Set fades, geometry and levels per clip, copy and paste geometry or levels between clips.
4. Take clips to Program; End All with Esc; use Goto 10/20/30 for cue-to-cue rehearsal.
5. Print the playlist as the paper run sheet.

## 9. What it does poorly (opportunities)
From the documentation, not from use.
- Mac only; the crew's Windows machines cannot run it.
- No timecode, no SDI card support, no audio engine beyond macOS defaults.
- Stills have no duration, so a slideshow needs a manual step (FAQ).
- Licence model is per machine with a USB key or internet activation; only one DT application at a time can run on a machine ("For performance reasons, only one DT Videolabs application should be run at a time", FAQ).
- Run lists live inside the app; there is no shared project record with equipment, cable or signal-flow data.

## 10. Licensing and legal
Proprietary, DT Videolabs, Inc. Licence options (License-info page): USB Enabler Key for the collection, or Internet Activation with a serial per application, single seat, one machine at a time; internet is needed only to activate or release. Demo mode exists in the USB version only, fully functional with a watermark (User Guide). EULA not read. The public User Guide PDF was read and paraphrased with short quotes; nothing was copied wholesale. No licence bypass, dongle emulation or decompilation is proposed.

## 11. Verification summary
| Claim | Label |
|---|---|
| Preview/Program model, playlist fields, keyboard list (v2.4) | Documentation verified |
| Plus X mixer, stills, freeze frame, TCP/UDP remote existence | Documentation verified (product page) |
| Plus X remote ports and command codes | Documentation verified (Plus X online guide, section 13); never sent to a running system, so replies and timing are not verified |
| macOS only, no Windows | Documentation verified (FAQ) |
| File format, internals, runtime behaviour | Not yet verified |

## 12. Next steps (proposals)
1. Decide whether StageBay should control Plus X, using section 13, and test the commands on a real Mac before any claim.
2. Decide whether a Preview lane belongs in Live Mode.
3. Check stills-with-duration and timecode as StageBay advantages in the Flashback bridge.

## 13. Follow-up: Plus X remote control (2026-12-20)
Source: DT Videolabs online user guide for PlaybackPro Plus X 4.0+ (Documentation verified). The guide's own text is not reproduced; command codes are interface facts and the descriptions below are paraphrased.

**Transport.** Remote options in the Network Setup menu: No Control, UDP Listen, TCP/IP Listen, DT18 and SimpleSync. UDP listens on port **7000**. TCP listens on port **4647**; the controller connects and the status line changes from Listening to Connected. The guide advises a static IP and says to disconnect the remote source before switching options. Note that port 7000 is also Resolume's default OSC port, so StageBay should not assume one port per machine.

**Commands** (plain short codes, not OSC; the guide does not state a line terminator, so framing is not verified):
- Preview: `GOxxx` load clip xxx, `TA` take to Program, `EP` play or pause, `ES` and `EE` mark in and out, `EI` and `EO` go to in and out, `E+` and `E-` step one frame, `EF` and `ER` set fast forward and reverse speed.
- Program: `GTxxx` load and take, `KL` end all playback, `PL` play, `PA` pause, `OP` toggle, `10`, `20`, `30` jump to that many seconds, `OI` and `OO` in and out points, `SL` and `EL` enable and disable the temporary loop, `O+` and `O-` step, `OF` and `OR` speeds.
- Show controls: `NX` and `PR` next and previous preview clip, `SIxxx` select clip by ID, `TIxxx` take clip by ID, `CL` clear preview, `SA` save show file, toggles and duration steppers for freeze (`FT`), link (`IT`, `I+`, `I-`), loop (`LT`, `L+`, `L-`), take duration (`T+`, `T-`), fade on take (`F+`, `F-`) and end-all fade (`K+`, `K-`).
- Inquiries (return text): all clip durations, names, numbers or IDs (`AD`, `AN`, `AU`, `ID`), loop status (`LS`), playback status (`PS`, 0 paused, 1 playing), preview clip duration, name, number (`VD`, `VN`, `VU`), program clip duration, name, number (`GD`, `GN`, `GU`), time elapsed and remaining (`TE`, `TR`) in 00:00:00:00 form, and show file name (`SF`). Commas inside returned names are replaced with periods.

**Implications for StageBay.** The command set is small and has a clean Preview/Program split that maps onto the cue types in Flashback and QLab. Inquiries give a polling feedback path, with no push events documented. Gaps for a rehearsal tool: no timecode, no per-clip volume or layer commands, and clip addressing by number or ID only. Nothing here was sent to a real unit.
