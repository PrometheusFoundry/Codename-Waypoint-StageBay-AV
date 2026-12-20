# Software audit: MadMapper (GarageCube)

- **Status:** PROPOSED. Docs only. Date 2026-12-20. Author: research thread, group B.
- **Class (spec section 23):** the spec asks for a **native Mapping Designer** (category A) informed by MadMapper. StageBay can also exchange data with MadMapper over OSC, Art-Net and Spout, Syphon or NDI (category B). Neither claim means StageBay recreates MadMapper.
- **Feature rows:** `docs/research/feature-matrix/madmapper.csv` (55 rows).
- **Overlap to avoid:** the Resolume audit covers edge blending and Advanced Output; the LED wall thread owns LED data. Share one geometry and blend model across them (spec 26.8: one routing model).

## Verification labels
Documentation verified = read on `madmapper.com` or `docs.madmapper.com` (vendor manual, MadMapper 6 pages, read 2026-12-20). Not yet verified = named but not read. Source-code verified, Behaviour observed, Hands-on tested: **none**. MadMapper is closed source, and this container has no GPU, display or licence.
**Update 2026-12-20 (follow-up pass):** `docs.madmapper.com` was blocked when the first version of this audit was written and is now allowed. This pass read these manual pages: Project File Structure, Project Backup & Recovery, Licensing Options, Soft Edge Blending, DMX Fixtures, DMX Fixture Definitions and OSC Commands & Channels List. Other manual pages (Surface Types, Warping, Space Scanner, Timelines, Modules, Preferences, Release Notes) are still unread. See section 13.

## 1. Sources actually read
| Page | Used for |
|---|---|
| `madmapper.com/` home | Product tour: Surfaces, Media Instances, Media Parameters, Input, Stage, Show Sequencer |
| `/madmapper/features` | Full specification list (engine, surfaces, effects, networking, DMX, devices, formats) |
| `/news/madmapper-6-2` | 6.2 release notes: Tasks, Notch, TouchDesigner, audio FX, new OSC task addresses, soft-edge black level compensation |
| `/pricing` | Try, rent and buy options, extensions, bundle |
| `/minimad`, `/extensions/madlaser`, `/extensions/madprojectorcontrol`, `/extensions/madai` | Companion products (limited content in the text extraction for three of them) |
| `/legal_mentions` | Site copyright terms |
| `docs.madmapper.com` | **Not reachable** (see above) |
Version: the site presents **MadMapper 6** with release 6.2. Earlier versions may differ.

## 2. Interface (from the home page tour and 6.2 notes)
- **Tour order:** Surfaces (quads, triangles, circles, meshes, each with its own media, opacity, blend mode, colour and FX), Media Instances (drop media on any surface), Media Parameters (speed, rotation and so on, "every setting is a live control you can drive from MIDI, OSC or DMX"), Input (choose which part of the media feeds each surface), Stage (warp each surface onto the building or object and see the output as the projectors will send it), Show Sequencer (cues into tasks and scenes, fire with GO, a timeline or a controller).
- **Show: Output** preview and an **extract** button to open an editor panel in its own window (6.2).
- Increased UI contrast in 6.2; Expert Mode saved in the project reveals advanced options.
- Lesson for StageBay's Mapping Designer: separate "what media feeds this surface" (Input) from "where the surface sits in the room" (Stage). That split matches StageBay's existing split between content and geometry.

## 3. Functional inventory
See the CSV. In short: surfaces (quad, circle, triangle, mask, lines), mesh warping with unlimited Bezier points, bezier masks with feathering, 3D object surfaces (OBJ), soft-edge blending, Space Scanner (structured light with a Canon DSLR), LED scanner, 3D camera calibration, multiple projector outputs (up to 8k each), video, image, audio and generative media, DMX (Art-Net 4, sACN, up to 4096 universes), MIDI and OSC with OSC Query, Spout, Syphon, NDI, Ableton Link, cues as parameter snapshots, a Show Sequencer with timelines, Tasks for theatre-style GO sequencing, calendar scheduling, and extensions MadLaser, Mad Projector Control (PJLink) and MadAI.
Vendor performance claim: "We tested 16x fullHD on a single PC in the lab" (features page). Not re-tested.

## 4. Technical architecture (from the features page)
64-bit; macOS 11 or newer and Windows 10 or newer; as many projector outputs as the GPU supports; maximum texture 16k (32k on an RTX 2080); FFmpeg-based or hardware decoder; native HAP; GLSL material editor with live coding; ISF and Quartz Composer file support; Notch blocks are Windows only (6.2). Language, rendering API and threading are not published; NOT YET VERIFIED.

## 5. Algorithms and calculations to reproduce independently
| Topic | What is known | What StageBay must do |
|---|---|---|
| Perspective warp of a quad | Standard homography, same maths as Flashback's `pinMatrix` (see the Flashback audit) | Implement and test with known point pairs |
| Mesh warping | Bezier mesh with unlimited points | Choose a mesh representation; test continuity at patch borders |
| Soft-edge blending | Overlap fade; 6.2 adds **black level compensation** to hide that projectors cannot reach true black | Golden tests with a synthetic two-projector overlap, including gamma; do not assume MadMapper's curve |
| Space Scanner | Structured-light patterns plus a camera give each projector pixel its position | Out of scope until hardware and licence are available |
| 3D calibration | Matches a 3D model to the real world from camera data | Research needed; method not published |
| DMX pixel mapping | Surface pixels sampled into fixture channels; CIE xy and HSI colour sampling in 6.2 | Reuse the LED wall crate's channel and universe maths |
No algorithm text was available. Where behaviour is not documented, StageBay must define its own and validate it against geometry fixtures.

## 6. File formats
- **MadMapper project file:** not documented in any page read. Extension, container and schema are unknown here. Demo projects cannot be opened by a licensed version, and 6.2 adds a project export archive option (release notes). No import or export of MadMapper projects should be promised.
- Fixtures: CSV fixture import is listed; the column layout was not read.
- Media: video MP4, H.264, H.265, MPEG, PhotoJPEG, ProRes, DNx, HAP with alpha; images JPEG, PNG, TGA, TIFF, EXR, BMP, GIF, SGI, HDR, RAW, PSD; audio MP3, WAV, AIF, AAC, M4A, AC3, WMA, FLAC, OGG; 3D OBJ; SVG line import; MiniMad exports mapped surfaces plus content for its player (features and MiniMad pages).
- Interchange candidates: OSC for live control; CSV for fixtures; surface geometry as a simple StageBay-owned JSON (corner points, mesh points) that a person can retype into MadMapper. Test with real files first.

## 7. Integration and API
| Interface | Documented in pages read | StageBay use |
|---|---|---|
| OSC in and out with OSC Query | Yes (feature list). Task control addresses given in the 6.2 notes: `/show/<bank>/tasks/go`, `start_by_number`, `start_next`, `start_previous`, `by_number/<n>/start`, `by_name/<task>/start`, `by_name/<task>/alternate_next/<target task>` | GO and task control from Show Control. The full dictionary is on `docs.madmapper.com`: NOT READ |
| MIDI in and out, device-specific mapping | Yes | Hardware control |
| Art-Net 4 and sACN out; Art-Net in | Yes | Video and LED module data |
| Spout, Syphon, NDI | Yes | Media Server routing diagram only |
| TouchDesigner module (.tox) and Notch blocks | Yes (6.2) | Shared with the TouchDesigner audit (other thread) |
| Ableton Link | Yes | Timing/sync |
| PJLink via Mad Projector Control | Yes (pricing page) | Projector power and shutter from StageBay is possible through the extension or directly over PJLink; direct PJLink was not researched |
| Plug-in or scripting SDK | None found in pages read; the manual has an Arduino/Firmata page (not read) | NOT YET VERIFIED |

## 8. Workflows (reconstructed from the tour, not run)
1. Configure projector outputs; set resolution and which screen each drives.
2. Create surfaces; set Input (which part of the media they show) and Stage position; warp with quad corners or mesh points.
3. Add media; set parameters; apply FX and masks; blend overlaps.
4. Build cues and a Show Sequencer; use Tasks for theatre GO.
5. Export to MiniMad or run live; control by OSC, MIDI or DMX.
Mapping Designer should start with steps 1 to 3 as data (projectors, surfaces, overlaps) and leave rendering to MadMapper or Resolume.

## 9. What it does poorly (opportunities)
From the documentation, not from use.
- Project data lives in one file per show; there is no shared record for projector placement, cable runs, power or rigging. StageBay can hold those next to the surface geometry.
- Space Scanner requires a Canon DSLR (Canon EDSDK), narrowing the calibration path.
- Extensions are priced separately (MadLaser, Mad Projector Control, MadAI credits).
- Key advanced features rely on third-party licences (Notch, TouchDesigner).
- The demo limits (watermark, DMX blackout every 30 s) make a full pre-visit rehearsal on a loan machine impractical.

## 10. Licensing and legal
Proprietary, MadMapper sàrl. Site content is copyrighted: "Any other use, including the reproduction ... of the content on this site, is strictly prohibited without prior written permission" (legal mentions). This audit paraphrases and quotes short phrases only; no images, tour screenshots or text blocks were copied. Licences: try (free, watermark), rent, or perpetual for the current 6.x; extra seat included with a purchase (pricing page). EULA not read. No licence bypass, scanner emulation or file extraction is proposed. Interoperability work would use OSC, DMX and exported files that the user owns.

## 11. Verification summary
| Claim | Label |
|---|---|
| Feature list (surfaces, DMX, networking, formats) | Documentation verified (vendor feature page) |
| 6.2 additions including task OSC addresses | Documentation verified |
| Project workspace layout, backups, autosave | Documentation verified (docs.madmapper.com) |
| OSC address dictionary and OSC Query | Documentation verified (docs.madmapper.com). Parameter ranges are not listed per address; not verified |
| Fixture definition files (`.mmfl`) | Documentation verified for existence and editor fields; the byte-level file layout is not documented, not verified |
| Internal layout of `.mad` project files | Not yet verified (manual describes the folder, not the file contents; no file examined) |
| Performance claims such as 16 full-HD outputs | Not yet verified (vendor claim) |
| Anything needing a running MadMapper | Not yet verified |

## 12. Next steps (proposals)
1. Read the remaining `docs.madmapper.com` pages listed in section 13 and update the CSV rows.
2. Use the free demo on a PC to export one sanitised project and inspect its container.
3. Agree one shared geometry and blend model for Resolume and MadMapper interchange before building the Mapping Designer.

## 13. Follow-up: findings from docs.madmapper.com (2026-12-20)
All items below are **Documentation verified** against the vendor manual for MadMapper 6, paraphrased. Nothing was run.

**Project container.** MadMapper 6 replaces the single `.mad` file with a workspace folder named `<Project>.madproject` (default `Documents/MadMapper/`). It holds the `.mad` project files (current and earlier saves), an Auto-Saves folder and a Resources folder for imported materials, generators and 3D objects. File > Collect External Resources copies referenced media into Resources, and File > Export Project To copies the whole project, optionally with resources. The `.mad` internal format is not described.

**Backups.** AutoSave writes a recovery snapshot at a configurable interval and never overwrites the saved project; a 10 second countdown lets an operator cancel it while live. Saving keeps the previous version as a backup, with a configurable maximum count. After a crash, the next launch offers to recover. The backup page names a `MadMapperProjectData/` sub-folder, while the workspace page names an Auto-Saves folder; the pages differ and which applies to which version was not verified. StageBay already has manual-only backup retention (project memory); the AutoSave countdown idea fits Live Mode.

**OSC.** Every parameter has a predefined address, and MadMapper supports OSC Query so tools such as Chataigne can browse the address tree. Documented groups: `/application/*` (view, preview mode, media add and remove, MadLight recorder), `/master/*` (levels, engine speed, Global BPM with Ableton Link switch and tap, freeze engine and outputs, test pattern), `/media/*` (select, restart, assign, per-parameter paths), `/modules/*`, `/outputs/*` (video, laser and DMX output enable, NDI, Spout/Syphon publish, snapshots) and `/timelines/Bank-N/*` (conductor transport, markers, columns, cue grid cells with fade time and position). Argument types: bool, float, int, string, nil. The page says the usual incoming port is 8000 and that predefined addresses bypass input and output range and filtering; ports are set in Preferences, so treat 8000 as a default to confirm. The page also lists `/application/exit`, `shutdown_computer` and `restart_computer`; a StageBay control surface must gate these behind confirmation. The `/show/<bank>/tasks/...` addresses from section 3 do not appear on this page, so that naming should be re-checked against the Tasks manual page.

**DMX fixtures.** Fixture types are fixture, line, circle and Bezier. Sampling filters are None, Box and Anamorphic. Definitions are `.mmfl` files, importable and exportable, with pixel grid size, size mode (fixed, LED strip, matrix), pixel type (RGB, RGBW, custom), pixel size, 16 addressing patterns, per-channel type, label and bit depth, and an option to skip channels 511 and 512. This maps well onto the LED wall thread's pixel-map data; interchange with `.mmfl` would need the byte layout, which is not published.

**Soft edge.** Applies to quads only. The manual recommends 10 to 20 percent overlap, an Auto Setup button for selected quads, width and power (gamma) per edge, and mask feathering for non-straight overlaps. Stacking uses 100 percent overlap. This gives the Mapping Designer concrete defaults and a gap: curved overlaps need mask-based blending.

**Licensing.** A seat is one computer. Temporary licences start at one seat for one month and never auto-renew; perpetual licences start at two seats, up to 20. Features are identical across tiers. Updates inside a major version are free; a new major version has an upgrade fee. MadLaser and Mad Projector Control are separate licences.
