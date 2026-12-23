# One cue UI: parity matrix for I MISS CUE, the Media Server player and QLab 5

Status: PROPOSED (draft). Date: 2026-12-23. Owner: Claude thread "Merge I MISS CUE and Flashback into one cue UI".
Every row is NOT RUN until a slice ships and is checked. "Have" columns were read from this repository
(`crates/showctl`, `apps/desktop-ui/src/cue_ui.rs`, `crates/showplayer/web/model.js`), not from running the apps.

## Why this is needed
StageBay has two cue lists today:
1. **Cues page** (`showctl`, `cue_ui.rs`, `show_run.rs`): memo, wait, light, osc, server (Resolume, Smode, Art-Net,
   OSC commands), go to, countdown. Stored in the project database (migrations 17, 29, 30, 35).
2. **Media Server page** (`crates/showplayer/web`, run by `crates/showplayer`): its own list in its own show file
   (`.stagebay-media`), with audio, video, image, text, timer and control cues, carts, groups, effects, outputs.

Mubeen's ask (2026-12-23): ONE cue UI, every feature of both, laid out like I MISS CUE and QLab.

## Look to follow (from the two apps people already know)
- QLab: cue list table (Q number, name, target, pre-wait, duration, post-wait, continue), playhead bar on the NEXT
  cue, big GO, inspector under the list with tabs (Basics, Triggers, Time and loops, Audio, Display, Effects),
  colour flags per row, groups with children, carts as a second view.
- I MISS CUE: one row per cue with colour block and notes, elements inside a cue (server item with ON, OFF or value),
  GO, BACK, GO TO, PANIC, STOP ALL, running clips with remaining time (red in the last 10 s), show clock.
- Rule from the design system: shared controls and classes only, no own colours or sizes
  (`docs/design/design-system-2026-12-23.md`).

## A. Cue types (rows = what one list must hold)
| # | Cue type | I MISS CUE | Player | QLab 5 | StageBay Cues page today | Target slice |
|---|---|---|---|---|---|---|
| T1 | Memo / note | yes | `memo` | Memo | Have | Have |
| T2 | Wait | Countdown | `wait` | Wait | Have (`wait`, `countdown`) | Have |
| T3 | Light (DMX, fades) | DMX lights | `light` | Light | Have (`light`) | Have |
| T4 | Network OSC | OSC commands | `network` (udp/tcp, osc/text/hex) | Network | Part (`osc`; no tcp, text, hex) | U3 |
| T5 | Server action (Resolume, Smode, trigger) | core feature | none | none | Have (`server`) | Have |
| T6 | GO TO / loop | GO TO | `goto` | GoTo | Have (`goto`) | Have |
| T7 | Audio file | none | `audio` | Audio | Missing | U1 |
| T8 | Video file | none | `video` | Video | Missing | U1 |
| T9 | Image | none | `image` | (video) | Missing | U1 |
| T10 | Text | none | `text` | Text | Missing | U2 |
| T11 | Timer (down, until, up) | none | `timer` | none | Missing | U2 |
| T12 | Group (parallel, sequence, playlist) | none | `group` | Group | Missing | U2 |
| T13 | Fade (target levels, curves) | none | `fade` | Fade | Missing | U2 |
| T14 | Start, Stop, Pause, Devamp, Load, Reset, Arm, Disarm, Target | none | same | same | Missing | U2 |
| T15 | MIDI, MIDI file, MTC timecode out | none | `midi`, `midifile`, `timecode` | MIDI, MIDI file, timecode | Missing | U3 |
| T16 | Script | none | `script` (off unless enabled) | Script | Missing | U4, refused until a safe design |
| T17 | Link (next starts when this ends) | Link | `linkNext` | Auto-follow | Have (`link`, `follow`) | Have |

## B. List and transport
| # | Function | I MISS CUE | Player | QLab 5 | Have | Slice |
|---|---|---|---|---|---|---|
| L1 | GO, standby, playhead | yes | yes | yes | Have | Have |
| L2 | BACK | yes | no | no | Part (engine, semantics ASSUMED) | S |
| L3 | GO TO number, PANIC, STOP ALL, set next | yes | partly | partly | Have | Have |
| L4 | Pause and resume | no | yes | yes | Have (engine) | Have |
| L5 | Pre-wait, post-wait, continue (none, continue, follow) | no | yes | yes | Part (post-wait only) | U1 |
| L6 | Cue colour, second colour once run | colour block | `color`, `color2` | flag | Part (colour block) | U1 |
| L7 | Notes per cue | yes | `notes` | yes | Have | Have |
| L8 | Hotkey per cue, global GO key | F13 to F24 | `hotkey` | yes | Part (global GO only) | U3 |
| L9 | Triggers: wall clock, timecode, MIDI per cue | no | yes | yes | Missing | U3 |
| L10 | Running list with remaining time, red last 10 s | yes | yes | yes | Have | Have |
| L11 | Carts (grid of buttons) | no | yes | yes | Missing | U3 |
| L12 | Armed or disarmed | no | yes | yes | Have | Have |
| L13 | Copy, paste, undo, drag to reorder | yes | yes | yes | Part (move up and down) | U1 |
| L14 | Cue sheet PDF | yes | no | print | Have (S slice, no button) | U4 |
| L15 | Crossfade or fade-to-black to next cue | no | `xfadeNext`, `ftbNext` | yes | Missing | U2 |

## C. Media cue properties (player `MEDIA`, `DISPLAY`, `LEVELS`, `TRIM`, `AFX`, `VFX`)
| # | Property group | Player fields | Have in StageBay list | Slice |
|---|---|---|---|---|
| P1 | File, start, end, loops, end action, rate, hold pitch, fade in or out | `file start end loops endAction rate holdPitch fadeIn fadeOut` | Missing | U1 |
| P2 | Output, layer, fit, opacity, position, scale, rotation, blend, replace layer | `DISPLAY` | Missing | U1 |
| P3 | Crop, soft edge, mirror | `CROP` | Missing | U2 |
| P4 | Volume, pan, mute, solo, device, gain automation | `LEVELS` | Missing | U1 |
| P5 | Input trim, channel mode, matrix, invert | `TRIM` | Missing | U2 |
| P6 | HPF, LPF, EQ, denoise, de-esser, compressor with sidechain | `AFX` | Missing | U2 |
| P7 | VST3 insert chain | `AFX.vst` | Missing (player has it) | U3 |
| P8 | Video effects (brightness, contrast, saturation, hue, blur, grey, sepia, invert) | `VFX` | Missing | U2 |
| P9 | Text style, live text modes, timer styles and bar | `text`, `timer` | Missing | U2 |
| P10 | Output windows, display placement, preview, blackout key | `outputs.js`, host | Media Server page only | U3 |
| P11 | Media tools (FFmpeg convert, waveform, scrub) | `mediatools.js`, `waveform.js` | Media Server page only | U3 |
| P12 | Pre-show check, show versions, crash recovery | `preshow.js`, `versionsui.js`, store | Media Server page only | U3 |

## D. Servers and outside control
| # | Function | Have |
|---|---|---|
| X1 | Server list, online light, simulation server | Part (storage, `servers_ui.rs`; NOT RUN on real servers) |
| X2 | OSC in (remote control of GO, BACK) | Have (`oscin.rs`) |
| X3 | MIDI in per cue and MSC | Missing |
| X4 | Read an I MISS CUE show `.json` | BLOCKED: no sample file; format not guessed |
| X5 | QLab as a remote target (OSC on 53000) | Missing, can use `osc` cue today |

## Slices (in order)
- **U1 media cues in the one list.** Cue kinds `audio`, `video`, `image` stored in the project; run by the player
  engine through the in-process link (not OSC on the network). Basics, Time, Display and Audio tabs; pre-wait,
  post-wait, continue; colours.
- **U2 control and style.** Group, fade, start, stop, pause, load, reset, arm, disarm, text, timer, effects.
- **U3 outside control and tools.** Triggers per cue, hotkeys, carts, MIDI, MTC, VST3, outputs panel, media tools.
- **U4 printing and the old page.** Cue sheet button, import of the player's `.stagebay-media` shows into the list,
  then the Media Server page keeps only the output and tools panels.
- **I1 I MISS CUE show reader.** Waits for a sample file from Mubeen.

NOT RUN everywhere: real Windows playback of a cue started from the unified list, real Resolume or Smode, macOS.
