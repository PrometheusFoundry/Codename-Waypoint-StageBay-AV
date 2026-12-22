# Flashback Player

> **Renamed from ShowPlayer (1.0.1).** Show files keep the `.showplayer` extension and open as before; OSC still answers on `/showplayer/…` (`/flashback/…` works too), so Companion setups keep working. On first start, the settings folder moves from `%APPDATA%\ShowPlayer` to `%APPDATA%\Flashback Player`. Folders named "ShowPlayer Converted" are still recognised; new conversions go to "Flashback Player Converted".

Cue-based show playback for video, audio, still images and text, with multiple video outputs
(window or fullscreen on any display / HDMI output) and OSC control for Bitfocus Companion.

## Start

Double-click **`Start Flashback Player.cmd`**.

(Requires Node.js LTS, installed with `winget install OpenJS.NodeJS.LTS`. Electron lives in `node_modules`.
If `node_modules` is ever deleted, run `npm install` and then `node node_modules/electron/install.js`
in this folder. That downloads Electron from its official GitHub release and checks it against the
bundled SHA-256 checksums.)

## Basics

- **Drag video, audio or image files** onto the cue list to create cues. Drop them on a row to insert
  after it, or onto the middle of a group to put them inside it. Drag rows to reorder them.
- The **playhead** (▶ in the left margin) marks the standby cue. **GO** (Space) fires it and moves to the next one.
- **Panic** (Esc) fades everything out over the panic time. Press it again for a hard stop. **Stop All**
  stops immediately. **P** pauses or resumes everything.
- Double-click a cue to fire it directly. The right-hand panel lists active cues with pause and stop buttons.
- Save shows as `.showplayer` files. Media is stored by path and also relative to the show file, so you can
  move a show folder (show file plus media) to another PC. Missing files show in red. Relink them all with
  File › Relink Missing Media… (or one by one with Basics › Replace…).

## Pages: EDIT and SHOW

Switch with the **EDIT / SHOW** buttons in the header, or **Ctrl+1 / Ctrl+2**.

- **EDIT:** build the show. Cue list or cart, the toolbar, and the inspector. In a cart, clicking a square
  **selects it for editing** and never plays it.
- **SHOW:** run the show. A big GO, standby cue and notes, a big countdown, Pause / Stop / Panic, the cue
  list or cart, and Active Cues. Nothing is editable: no toolbar, no inspector, and no delete, paste or drop.
  Clicking a cart square plays it.

## Layout

The window opens maximised and is laid out so that **nothing scrolls except the cue list** (and the cue
library in the cart sidebar).

- **Left sidebar (Lists & Carts):** switch between the Main Cue List and your cart pages. On the EDIT page
  a cart also shows a cue library you can drag from.
- **Centre:** the cue list, or the selected cart grid.
- **Right:** Active Cues. **Bottom (EDIT only):** the inspector for the selected cue(s).
- **Status bar:** show or hide the sidebar, the inspector and the active panel.

## 1.3.0

- **Timer cue** (toolbar → Timer): a timer drawn on an output like a text cue. Put `{t}` in its text where the time goes (e.g. "Back in {t}").
  - **Count:** down from a duration, down to a time of day (HH:MM), or up (stopwatch).
  - **At zero:** hold on 00:00, overtime (+0:12, counting up), show a message, or stop the cue (its fade-out ends exactly at zero; Auto-follow / Link to next then fire).
  - **Format:** auto (m:ss, h:mm:ss past an hour), hh:mm:ss, mm:ss with minutes past 60, or seconds only; optional tenths; steady (fixed-width) digits.
  - **Colours:** warning and critical colours from times you set (the operator's timers follow the same times), optional 1 Hz flash when critical / at zero.
  - **Progress bar** across the top or bottom of the output, taking the warning colours.
  - **Live adjust:** −1 min / −10 s / +10 s / +1 min and Restart in the Timer tab while it runs (when stopped they change the start value). Over OSC: `/cue/<n>/timer/add <seconds>` (negative takes time off) and `/cue/<n>/timer/restart`.
  - Font, size, colour, box, outline, shadow and position are on Text & Style / Display, as for text cues.
- **Fix:** the header timer flickered between red and white while an untimed text, image or group cue played.

## 1.2.0

- **Line icons** everywhere (no more emoji): one monochrome set, bundled with the app.
- **Dark window frame and menus:** the title bar is a dark strip with the File / Edit / Show / View / Help menus drawn in the app (all shortcuts unchanged); dialogs, right-click menus and output / cart window frames are dark too.
- **Flat cart tiles:** hairline borders, inset feedback rings (no glow, tiles never change size), colour as a top stripe, thin progress bar.
- **Header:** a thin progress line for the cue on the big timer, and an output level meter (loudest playing cue, peak hold).
- **Fonts:** Inter for the interface and JetBrains Mono for numbers, bundled (SIL Open Font License, see src/fonts).

## 1.1.0

- **New look (Scope):** near-black surfaces, hairlines, monospace numbers and labels, green for live / selected, amber for warnings.
- **Settings panel in aligned columns:** every tab is split into titled columns with right-aligned labels (e.g. Time & Loops: Segment · Speed and fades · Next cue).
- **Esc / PANIC: Fade or Cut** - FADE / CUT switch next to PANIC (also Settings › General). Fade: everything fades out over the panic time, press again to cut. Cut: everything stops at once.
- **Hotkeys follow MULTIPLAY:** a hotkey acts like clicking the cue's cart square (when that cart is on screen) or like GO from the list, so MULTIPLAY off stops the other cues.

## 1.0.2

- Fixed: trimming a **looping** audio cue (in / out points on the waveform) while it plays now changes what you hear right away. Before, a looping cue kept playing its old region until it was started again.

## New in V1 (since the last test build)

- **Transitions reworked** (Time & Loops › Crossfade / Fade to black, set on the outgoing cue). They happen at
  the **end** of that cue and start the next cue by themselves (next cue in the list or group, or the next
  square when it was started from a cart; with Link to next, the last one wraps to the first):
  - **Crossfade**: the next cue starts "time" before the end and the two meet on the same layer: the new one
    fades in over the old one, which stays at full until it's covered. No dip, no black. Audio overlaps.
  - **Fade to black**: the last "time" of the cue ramps smoothly down to black; at black, the next cue starts
    (with its own Fade in, if it has one).
  - The start of the cue is never touched, and the cue's own Fade out is skipped while a transition is set.
  - Starting another cue by hand while it plays (cart or list with MULTIPLAY off) uses the same transition.
- Each transition is one compact field: tick box + duration, always shown (dimmed when off), so nothing moves.
- **Non-16:9 video** (Media Tools › "Non-16:9 video"): 4:3 VHS, portrait / rotated phone video, scope…
  - **Keep original shape** (default): converted as is; the cue's Display › Fit decides how it fills the screen
    live (Black bars / Fill (crop edges) / Stretch / Native size), no conversion needed.
  - **Black bars / Fill (crop edges) / Stretch**: non-16:9 videos are converted to a 16:9 frame that way.
    The frame is as tall as a 4:3 picture, or as wide as the long side of a portrait / scope picture.
  - Every conversion now turns non-square pixels (SD, DV, anamorphic) into square pixels, so the picture keeps
    its true shape in any player; phone rotation is taken into account.
- **Conversion fix** for VHS / capture-card ProRes whose frames carry invalid colour tags.
- **Compatibility check** (66 files): H.264 (MP4/MOV/MKV/TS/AVI/FLV, 8/10-bit, 4:2:2), HEVC, VP8, VP9 (10-bit),
  AV1, MPEG-2 (MPG/TS/VOB), MPEG-4/Xvid/DivX, DV, MJPEG, WMV, FLV1, Theora, H.263 (3GP), ProRes 422/4444,
  DNxHR (MOV/MXF), CineForm, FFV1, HAP, Animation, PNG, v210, UtVideo, HuffYUV; audio AAC, MP3, Opus, Vorbis,
  FLAC, PCM, ALAC, AC-3, E-AC-3, DTS, WMA, MP2, AIFF. Every file either plays directly or is converted
  automatically, and every converted copy plays with its sound. AC-3 / E-AC-3 / DTS / ALAC audio would play
  silently in Chromium, so those files are converted.

### Logs & feedback (V1)

- **Show › Logs** and **Help › Logs** (also Settings › General): *Open Logs Folder*, *Open Current Log*,
  *Create Feedback Report…*.
- The log (`%APPDATA%\Flashback Player\logs\showplayer.log`, kept under 2 MB, the previous one as
  `showplayer.old.log`) records start-up info (version, Windows, CPU, RAM, GPU, displays), errors and warnings,
  crashes, error messages shown to the operator, shows opened / saved, outputs opened / closed, and conversions
  (failed conversions also leave FFmpeg's full report next to it).
- *Create Feedback Report…* saves one text file (on the Desktop by default) with a space to describe the
  problem, the system summary and the last 400 log lines: that single file is what to send.

### Pre-V1 hardening (stress test, see STRESS-TEST.md)

- Stopped cues no longer keep loading the audio engine (their effect chain is cut and their processors stop).
- Much faster with big shows: GO with 2 200 cues 358 → 36 ms; undo 89 → 20 ms.
- Denoiser 1.6–1.8× lighter (same sound); fades lighter; undo history capped at 64 MB.
- The header keeps the same height whether or not the standby cue has notes.

## New in V11

- **Crossfade to next cue / Fade to black to next cue** (reworked in V12, see above).
- **⏻ Bypass all effects** at the top of Audio Effects: turns off the whole built-in chain (denoise, filters, EQ,
  compressor, de-esser) in one click; the settings are kept.
- **Countdown warning colours** (orange in the last 10 s, red in the last 5 s; the threshold is set in Settings ›
  General) on every timer: header, cue list, Active cues, cart tiles and the pop-out cart.
- **Pop-out cart**: buttons in a fixed, centred spot (long names / timer no longer move them). Pause All ↔ Resume
  All keeps its width everywhere.
- **Show page header**: the big timer has a fixed box that fits up to h:mm:ss.s, and no longer overlaps Video Black.
- **ProRes (and other) conversions**: the first tracks that really contain frames are picked and mapped by track
  number (empty placeholder tracks are skipped), with bigger buffers for high-bitrate files. If a conversion still
  fails, FFmpeg's full report is saved and its location shown in the error, so it can be diagnosed.
## New in V10

- **▣ Preview** (status bar): live thumbnails of the open video outputs at the top of the right panel, at about
  15 fps. It's a capture of the output window itself, so effects, colours, blend, text, corner pin and Video Black
  all show. Click a thumbnail to identify the outputs. **Off = completely off**: no capture runs.
- **≋ Scrub** is now a status-bar button like Inspector and Active, on both pages and in list and cart views. Off =
  the strip is gone (nothing drawn).
- **↻ EDIT LOOP** (Edit page, list bar and cart bar): GO / play / stop / end keep the same cue selected and standing
  by, so you can replay it while adjusting. **EDIT FOLLOWS SHOW** is in the list too: off = coming back to the Edit
  page restores the cue you were editing.
- **Carts up to 24 columns × 16 rows**. Changing the column count keeps tiles on their row / column; tiles that no
  longer fit move to free squares.
- **De-esser 🎧 Listen**: hear only the band being detected (Freq / Q), to tune it by ear.
- **EQ voiced after an SSL channel strip** (same knobs):
  - shelves have the console's small opposite "bump" just past the corner
  - the mid bell narrows as you boost / cut harder (proportional Q)
- **Input trim starts at −3 dB** on new cues (room to boost). Double-click still resets to 0 dB.
- **Text templates** (Text & Style tab, text cues only): the menu now keeps showing the applied template. Each one
  sets a ready-made look; hover for what it does, and everything stays editable.
## New in V9

- **Show page header**: the transport buttons stay in one fixed, centred place. Long cue names are cut with "…";
  hover the name for the full text.
- **Compressor › Sidechain**: a small dropdown picks another cue as the key. That cue's sound (after its fader) drives
  the compressor, e.g. a voice ducking music. It works across windows and devices (video cues too). The GR meter shows
  the reduction.
- **Cart**:
  - With several tiles selected, press and drag any of them (or Shift+drag) to move the whole selection. A plain
    click without dragging selects just that tile.
  - Dropping or pasting more cues than fit grows the cart, as square as possible (4×4 → 4×5 → 5×5 …), and only when
    needed.
- **MULTIPLAY for the cue list** (Show page, list view):
  - On (default): list cues play together, as before.
  - Off: GO stops the other cues started from the list.
  - OSC `/multiplay` acts on the list when it's shown.
- **Right-click a cue row**: Copy, Paste, Duplicate, Group, Ungroup, and Delete (deleting a group removes the cues
  inside it). Delete / Backspace still works too.
- **Waveforms are made by FFmpeg** for every file (streamed: no size limit, little memory, no freeze on long files),
  with the same resolution and clip marks taken from the full sample rate. Already-drawn waveforms are reused.
- **ProRes and other conversions**:
  - An empty or unreadable audio track no longer makes the conversion fail. It converts without that track and says so.
  - Separate mono tracks (camera / recorder files) are merged into stereo.
- **Installer**: installing a new version first removes the previously installed one (and its old "Flashback Player Vx"
  shortcuts). Settings and shows are kept, and your installer files are never touched.
## New in V8

- **Hold pitch** (Time & Loops, next to Rate): on = speed changes keep the pitch; off = pitch follows speed.
- **Ctrl+Z never removes a cue** from the list or a tile from a cart. Adding cues / assigning tiles isn't an undo step,
  and undoing a move, delete or regroup puts things back without taking anything away.
- **Carts:**
  - **Delete** clears the selected tiles only. The cues stay in the list and on any other tile.
  - **Copy / paste tiles**: select tile(s), Ctrl+C, select the destination tile, Ctrl+V. Each pasted tile gets
    its own exact copy of the cue, so copies are independent.
  - **Drag several selected tiles** to move them together; tiles in the way swap into the freed places.
- **Link to next** (Time & Loops checkbox, or Square tab in a cart, 🔗 in the list / on the tile): when the cue ends,
  the cue below it starts (in its list or group) or the next tile (when started from a cart). The last one links back
  to the first.
- **Groups**: "Play children in sequence" now plays every child in order. The group's Basics tab has a **Play order**
  list (drag, or ↑ ↓) like the VST order. Dragging cues inside the group in the list also sets the order. Each group
  keeps its own order.
- **De-esser**: detection follows the Freq knob (and Bell Q). The separate HP/LP detection knobs are gone.
- **Vocal denoise** is gentler and more natural: smoother residual noise (≈ 35–40 % less "flicker"), smaller maximum
  reduction per setting (40 % ≈ −7 dB, 100 % ≈ −18 dB).
- **Audio tab**: Output (compact) · Input · Channels (narrow) · Level.
- Header: the Outputs badge is gone; the ⚙ opens Settings and turns amber (⚙ !) if a test pattern or corner-pin
  editing is still on. The Show page header no longer squeezes the EDIT / SHOW buttons.
- **Playback**:
  - A warning appears when a video would play without hardware decoding (e.g. camera 4:2:2 10-bit H.264 not
    converted yet) or is still converting.
  - Flashback Player runs at "above normal" priority.
  - Seamless video loops let the outgoing pass's sound finish (no click).
  - LOOP ALL pre-decodes its audio for gapless loops.
## New in V7 (video)

- **Standby preload**: the next video waits paused on its first frame on its (open) output, so GO shows the
  picture instantly (measured: 0 ms vs 34–63 ms cold on 4K / 1080p60). Settings › General.
- **Seamless video loops**: looping video uses two players that take turns, switched on the output's own screen
  refresh. The loop point lands on the right frame, give or take one refresh. The old single player froze one extra
  frame at every loop.
- **◼ Video Black** (B, OSC `/blackout [0|1] [fade]`): fades every output to black, and audio keeps playing.
- **Per output** (Settings › Video Outputs): background when idle (black / colour / image), **test patterns**
  (bars, grid, grey ramp, name & resolution, solid colours; also Show › Test Pattern and OSC `/pattern`), and a
  **corner pin**. Tick it, then ⌖ Edit corners and drag the 4 yellow handles on the output (arrows nudge,
  Shift ×10). Off = no warping and no extra work. A test pattern still on shows as **PATTERN** on the Outputs badge.
- **Layers**: **Blend mode** (Screen, Add, Multiply, Overlay…) and **Replace layer** (starting the cue fades out
  whatever else is on that output + layer, over its fade-in) in Display & Geometry.
- **Text & Style tab**: installed fonts, italic, outline, shadow, box, margin, spacing, vertical position, and
  templates (lower third, title, subtitle, corner bug, countdowns, clock). **Live text**: clock, countdown (from a
  duration or until a time of day) or count-up. Put `{t}` in the text to place the time ("Starts in {t}").
- **Media Tools**:
  - Files with **transparency** are detected. Choose **Keep** (WebM VP9 with alpha, plays over lower layers) or
    **Flatten** (normal video, transparent areas become black). You're asked on import. WebM files that already
    have alpha play as they are.
  - **Interlaced** video is deinterlaced, **HDR** (PQ/HLG) is converted to SDR, and **variable frame rate** (phones,
    screen recordings) is made constant.
- **Thumbnails**: one still per video, made once and cached, in the cue list, on cart squares and in Basics.
- **Frame stepping**: ◀| |▶ on the scrub strip and waveform (or `,` `.` / ← → on the waveform). Timecode is
  shown, and in/out points snap to frames.
- **Pre-show check** (offered when you go to the SHOW page; Enter skips it; also Show › Pre-show Check,
  Ctrl+Shift+P):
  - Checks missing media, formats, outputs (disconnected display, closed output, pattern / black still on), audio
    devices, VST plug-ins and sleep blocking.
  - The optional **playback test** plays each video on this computer and counts dropped frames, and offers a
    1080p copy for 4K files the PC can't keep up with.
- **Keep display awake** on the Show page / while cues play (no sleep, no screensaver).
- **Undo for inspector edits**: Ctrl+Z now undoes knob, field and waveform changes in order (a drag is one step).
  It also changes a cue that is playing, and a toast says what was undone.
- **Crash recovery**: unsaved changes are copied every ~20 s. If Flashback Player didn't close normally, the welcome
  screen offers **Recover unsaved show**. If the window itself crashes, it reloads.
- **File › Relink Missing Media…**: pick a folder and every missing file is found by name (sub-folders too).
  Relinking one file by hand also looks for the others next to it.
- **File › Collect and Package Show…**: copies the show and all its media into one folder (`Media\` + the
  show file) that opens on any computer.
## New in V6

- **Startup choice:** when Flashback Player opens it offers **Load last saved session**, **Load a session…**
  or **New session**.
- **Autosave** (File › Autosave): turn it on or off and pick the interval (1, 2, 5, 10, 15 or 30 minutes).
  It's on by default, every 5 minutes. It saves the show file when there are unsaved changes. A show
  that has never been saved gets a backup copy, and a reminder to use Save As.
- **No GO button:** **Space** plays the standby cue, or click a cue or square. The header shows the
  standby cue.
- **When a cue finishes** (plays to the end, holds its last frame, or is killed with Esc), the next cue
  becomes the selected standby, ready for Space. In a cart, that's the next square. If you picked
  something else while it played, your choice is kept.
- **Audio tab:** Audio Levels and Audio Trim are combined into one **Audio** tab, with nothing removed:
  device, mute, volume, pan, meter, trim, channel routing, polarity, in/out, fades, **play count +
  Loop ∞**, gain automation and the waveform.
- **Gain automation (purple line)** on the waveform in Audio and in Time & Loops:
  - Click **✎ Gain**, then click to add points and drag them.
  - Right-click, Alt-click or double-click a point, or select it and press Delete, to remove it.
    **Clear gain** removes all points.
  - Tick **Gain auto** to make the volume follow the line. The Volume knob then follows it live and
    shows **AUTO**; untick Gain auto to set the volume by hand again.
  - The line is also shown, read-only, on the scrub strip.
- **De-esser** (Audio Effects, with its own ⏻):
  - **Thresh:** the level above which it cuts.
  - **Freq** and **Bell Q:** the bell (notch) that gets turned down.
  - **HP** and **LP:** the detection band.
  - All frequencies cover 20 Hz–20 kHz, with a gain-reduction meter. Measured on a test file: about 11 dB
    less sibilance.
- **Scrub strip in the pop-out cart** (selected square), with its own Hide/Show. On the Show page it hides
  and shows the same way.
- **Right-click a cart** (sidebar or cart tab) to **Rename** or **Delete** it. Deleting the last cart
  leaves a fresh empty one.
- **MULTIPLAY and LOOP ALL are per cart.**
  - Each cart has its own toggles, off by default.
  - LOOP ALL loops only that cart's cues.
  - MULTIPLAY OFF only stops the other cues of the same cart.
  - The OSC commands `/multiplay` and `/loopall` act on the cart currently shown.

## New in V5

- **Scrub strip** at the bottom of the Show page and of the List view on the Edit page.
  - It shows the waveform of the selected cue (or the selected cart square) and changes when the
    selection changes.
  - Click or drag on it to **jog** the cue: the picture and audio follow the pointer. A cue that isn't
    playing loads **paused** at that spot, so the video shows that frame on its output. Press **Play** to
    run from there.
  - **Last 30 s** and **Last 10 s** jump near the end. **⏮** goes back to the start.
  - Drag the **tab in the middle of its top edge** to resize it. **▾ Hide** or double-click the tab to
    collapse it.
  - This strip only scrubs. Trimming stays in Time & Loops and Audio Trim.
- **⟲ LOOP ALL** sits next to MULTIPLAY on the Show-page cart and the pop-out. It's **off** by default.
  When on, every audio and video cue loops. When off again, each cue goes back to its own play count, and
  a cue that has already passed its count finishes the current pass. OSC: `/loopall` toggles it,
  `/loopall 1` or `/loopall 0` sets it.
- **↺ Reset Cues** is now also in the pop-out cart window.
- **Cart multi-select** (Edit page): Ctrl-click squares to add or remove them, Shift-click for a range,
  and Ctrl/Shift-click cues in the sidebar library. The cue tabs then edit all selected cues together.
  The Square tab sets colour and click behaviour for all of them, or clears them.
- **EDIT FOLLOWS SHOW** (cart Edit page): when on, the cue being edited follows the square you click on
  the Show page or in the pop-out.
- **VST3 Plugins tab:** the insert chain is on the left. A plug-in browser on the right has a **search**
  bar and **All / ★ Favourites** tabs. Click ☆ to favourite a plug-in; favourites are kept per computer.
  Double-click or **+ Add** puts a plug-in on the chain.
- **Vocal denoise** now has its own **⏻ on/off** button, like the other effect sections.
- **Copy / Paste** buttons in the Edit toolbar (also Ctrl+C / Ctrl+V). A pasted cue is an **exact copy**
  of every setting, including the current plug-in settings. Only the cue number changes.

## Played cues and Reset

Once a cue has played, it turns **grey** in the cue list and on cart squares, so you can see what's
been used. **↺ Reset Cues** (header button, Ctrl+R, or OSC `/reset`) restores every cue to its normal
colours. A greyed cue still works: firing it again plays it normally.

## Formats, Media Tools and sample rate

Flashback Player accepts anything FFmpeg reads (MP4, MOV, MKV, AVI, MXF, MTS, WAV, AIFF, MP3, AAC/M4A, FLAC…).

- Files the playback engine plays natively are used as they are. That covers H.264 8-bit, HEVC/H.265
  (hardware-decoded on this PC, including 10-bit and 4K), VP9/AV1, AAC, MP3, WAV, FLAC and Opus.
- Anything else (ProRes, DNxHD, 10-bit or 4:2:2 H.264, PCM audio inside MOV/MP4, AIFF, AVI…) is
  **converted automatically on import** to a playable MP4 or WAV. Streams that are already fine are copied
  untouched; only the rest is re-encoded, using Intel Quick Sync when available. The list shows
  "⏳ converting n%" while it works. Converted files go in a `Flashback Player Converted` folder next to the
  original, which is never changed.
- **🎞 Media Tools** (toolbar, Ctrl+M) lists every media file with its format, video and audio details and
  status. It can **Convert unsupported** files and **Conform sample rate**, which converts every audio
  track that isn't at the show rate.
- **Show sample rate** (Media Tools, or Settings › Audio; default 48 kHz): every cue is mixed at this rate,
  whatever its file's rate.
- FFmpeg lives in `native/ffmpeg` (a copy of the same build the YouTubeDownloader uses).

## Audio effects (knobs)

Audio Levels, Audio Trim and Audio Effects use channel-strip **knobs**: **Vocal denoise**, High-pass,
Low-pass, a 3-band EQ (with Low/Mid/High frequency and Mid Q), a compressor with a gain-reduction meter,
Volume, Pan and Trim.

**Vocal denoise** is a single knob that removes steady background noise (hiss, hum, air conditioning,
room tone) behind voices. It learns the noise by itself within about 2 seconds. Measured: about 13 dB less
noise at 60 % and about 20 dB at 100 %, with the voice unchanged. It adds about 21 ms of latency once it's
turned up.

**Play count + Loop** (Time & Loops): tick **Loop ∞** to repeat forever (exit with Devamp or Stop).
Untick it to go back to the previous play count. Looping audio cues play from memory, so loops are
seamless with no gap at the loop point. Video loops have a very small gap (about 10–30 ms) at each loop.

- Drag a knob up or down (hold Shift for fine control), or use the mouse wheel.
- Double-click a knob to reset it. Click its value to type an exact number.
- **⏻** turns a whole section on or off.

## VST3 plug-ins

Every audio and video cue can have a **stereo VST3 insert chain** (tab **VST3 Plugins**). It runs after
the built-in Audio Effects and before pan and fader.

- **+ Add VST3 plugin…** adds a plug-in, **🎛 Edit** opens its own window, and ↑ ↓ reorder the chain.
- **Bypass** bypasses one plug-in. **Bypass chain** bypasses all of them. Bypass is instant, and the latency
  stays the same, so the timing never jumps.
- Plug-in settings are saved inside the show file and restored when the show opens.
- **Settings › Audio** has the plug-in folders (`C:\Program Files\Common Files\VST3` plus your own),
  **Rescan**, and the **VST buffer**. The buffer sets the added latency: 2048 samples is about 48 ms
  (recommended), 1024 is about 27 ms, 4096 is about 91 ms. Cues with plug-ins start silent until
  their chain is ready (a few tens of ms), so unprocessed audio never leaks out.
- Plug-ins run in a separate helper process, `native/bin/sp-vsthost.exe`, and are scanned one by one in
  isolated processes. A crashing plug-in can't take Flashback Player down; the host restarts on next use.
- `native/test-plugins/again.vst3` is Steinberg's sample **AGain** plug-in, built from the SDK, for testing.
  Its folder is already added in Settings › Audio. Remove it there if you don't want it listed.
- Only VST3 is supported. Steinberg no longer distributes the VST2 SDK.

**Rebuilding the host** (only needed if you change `native/host/main.cpp`). It needs the Visual Studio 2022
Build Tools (C++ workload) and the VST3 SDK in `%LOCALAPPDATA%\spb\vst3sdk`:

```
cmake -S native/host -B %LOCALAPPDATA%\spb\build -G "Visual Studio 17 2022" -A x64
cmake --build %LOCALAPPDATA%\spb\build --config Release --target sp-vsthost
```

Then copy `Release\sp-vsthost.exe` into `native/bin`. The VST3 SDK is MIT-licensed
(`native/bin/VST3_SDK_LICENSE.txt`). VST is a trademark of Steinberg Media Technologies GmbH.

## Waveform editor

In **Time & Loops** and **Audio Trim**, audio and video cues show a waveform (stereo shows as L/R lanes):

- Drag the **green I** and **red O** handles to set the in and out points. Drag the **yellow squares** to set
  the fade-in and fade-out. The number fields update as you drag.
- Click in the waveform to place the cursor. While the cue is playing, click or drag to scrub.
  **▶ Preview** plays from the cursor without triggering auto-continue.
- Mouse wheel zooms around the pointer. Shift+wheel, or dragging the time ruler, scrolls. Double-click
  (or F) shows the whole file. **Zoom to trim** frames the in/out region.
- With the waveform focused, **I** and **O** set the in/out point at the play position (or the cursor).
- The waveform height follows Audio Trim › Input trim. Red shows where the trimmed signal would clip.
- Waveforms are computed once per file and cached.

## Carts

A cart is a grid of square buttons. Each square is linked to a cue in the cue list, so it uses that cue's
settings and shows its live state from any source (GO, the list, hotkeys, OSC), with a progress fill and
its countdown.

**Feedback colours** (inspector › **Cart Settings**, per cart):

| Preset | Playing | Standby / preview | Paused | Holding |
|---|---|---|---|---|
| On-air (default) | red | green | amber | dark red |
| Classic | green | amber | orange | blue |
| Stage blue | blue | green | amber | purple |
| High contrast | white | yellow | orange | cyan |

Feedback is shown on the square's **border**: playing is a thick border in the playing colour, paused is
a dashed border, and standby is a border in the standby colour. The square keeps its own colour.

Pick a preset or set your own colours with the colour pickers. **Standby** is the cue the next GO will
fire. **Preview** is a cue being auditioned from the waveform editor. Each square's own colour shows as a
softer tint when idle, so a full-strength fill always means a feedback state.

- **EDIT page:** click a square to select it. The inspector then shows:
  - **Square:** which cue it plays, its label (line breaks allowed), its colour (swatches or a full
    colour picker), and what a click does (*start / stop*, *always restart*, *start / pause*).
  - **Cart Settings:** name, grid size (up to 12×12), feedback preset and colours, pop out, delete.
  - The cue's own tabs (Basics, Audio Effects…), so you can edit the cue right there.
- **EDIT page:** drag cues from the sidebar library, or media files from Explorer, onto squares. Drag a
  square onto another square to move or swap them. **+** adds a cart page.
- **SHOW page and pop-out window:** click a square to play it, using that square's click behaviour.
  Start / stop is the default. The small ❚❚ and ■ buttons pause or stop it.
- **Space in a cart** acts only on the **selected square** (the last one clicked, or moved to with the
  arrow keys), using that square's behaviour. With start / stop, Space starts it, then stops it. It never
  jumps to the next square. In the cue list, Space is still GO.
- **MULTIPLAY** (top of the cart on the Show page and pop-out): **OFF** by default. When it's off,
  starting a square stops everything else that's playing, so only one cue plays at a time. Turn it on to
  play several squares together. OSC: `/multiplay` toggles it, `/multiplay 1` or `/multiplay 0` sets it.
- **⧉ Pop out** opens the cart in its own window, with GO / Pause / Stop / Panic and the standby cue.
  Put it on a touchscreen or a second monitor.

## Cue types

| Type | What it does |
|---|---|
| Video | Plays on a chosen output, with audio to a chosen device. Loops, in/out points, rate, hold last frame, fades, geometry, video effects, audio effects. |
| Audio | Plays to a chosen audio device, with trim, pan, EQ, filters, compressor and loops. |
| Image | Still image on an output. Duration 0 = stays up until stopped. |
| Text | Title or lower-third text on an output. |
| Fade | Fades a target cue's level and/or opacity, optionally stopping it at the end. |
| Wait | Pauses a sequence for a set time. |
| Group | Starts all children together, or plays them as a sequence (playlist). |
| Start / Stop / Pause | Controls another cue. Stop and Pause with no target act on everything. Stop can fade out. |
| Devamp | Makes a looping cue finish its current pass, then end (or move on). |
| Go To | Moves the playhead to a target cue. |
| Memo | A note only. Does nothing. |

**Continue modes** (Basics tab): *Auto-continue* fires the next cue after pre-wait + post-wait.
*Auto-follow* fires the next cue when this one ends. **Timer display** sets whether a cue counts down
(remaining) or up (elapsed) in the list, the active panel and the big clock.

**Assigning outputs to many cues:** select several cues (Ctrl/Shift-click), or select a group, then change
Video output / Audio output device / levels in the inspector. The change applies to every selected cue,
including the children of selected groups.

## Video outputs

Settings › Video Outputs: add as many outputs as you need. Name each one, choose *Window* or
*Fullscreen*, and pick the display (for example your HDMI projector). Each visual cue picks its output in
Display & Geometry. **Identify outputs** shows each output's name on its screen.

## Bitfocus Companion (OSC)

1. In Flashback Player, open Settings › OSC / Companion. It listens on **UDP port 53100** by default.
2. In Companion, add a **Generic: OSC** connection. Target IP = this PC's IP (127.0.0.1 if Companion runs here), port 53100.
3. Make buttons that send these addresses (no arguments needed unless shown):

| Address | Action |
|---|---|
| `/go` | GO |
| `/go <n>` | Jump to cue n and GO |
| `/stop` | Stop all |
| `/panic` | Panic fade (send twice = hard stop) |
| `/hardstop` | Immediate stop |
| `/pause`, `/resume`, `/togglepause` | Pause or resume everything |
| `/next`, `/prev` | Move the playhead |
| `/select <n>` | Put the playhead on cue n |
| `/cue/<n>/start` | Fire cue n (`/stop`, `/pause`, `/devamp`, `/select` also work) |
| `/cue/start <n>` | Same, with the cue number as an argument |

Every address may also start with `/showplayer` (e.g. `/showplayer/go`).

**Feedback:** set *Send status to host* to the Companion PC and pick a port (e.g. 53101). Flashback Player then
sends `/showplayer/playhead/name`, `/showplayer/playhead/number`, `/showplayer/active/name`,
`/showplayer/active/remaining`, `/showplayer/active/elapsed`, `/showplayer/active/count` and
`/showplayer/state` (idle / playing / paused), which Companion can show on buttons.

If Companion runs on another computer, allow UDP 53100 through Windows Firewall when Windows asks.

## Formats

Plays anything Chromium can decode: H.264/AAC MP4, VP8/VP9/AV1 WebM, MP3, WAV, AAC/M4A, FLAC, Ogg/Opus,
PNG/JPG/GIF/WebP/SVG. HEVC works if the PC has hardware support. **ProRes and DNxHD are not supported.**
Transcode those to H.264 first (the YouTubeDownloader's FFmpeg can do this).

If a file has a damaged frame (decode error), Flashback Player reloads it and resumes just past the bad spot
(up to 3 times per run) instead of dropping the cue.

Waveforms are drawn for files up to 1.5 GB.
