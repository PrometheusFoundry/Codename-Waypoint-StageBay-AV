# AV OFFICE and I MISS CUE: analysis against StageBay

Date: 2026-12-22. Status: PROPOSED (analysis only, no code). Author: Claude (thread
"Analyse AV Office and I Miss Cue for StageBay").

## 0. Method and limits

Both packages were treated as untrusted data. Nothing was executed. Each zip was copied to
its own empty directory outside the repo and extracted there. The `.exe`, `.dmg`, `.dll`,
`.pak` and `.bin` files were skipped.

The "reverse engineering" skill (`/rea`) that Mubeen asked for is NOT available in this
session: it is not in the skill list and not on disk. The same method was followed by hand
and the skill is not claimed as used.

| Material | What was read | Status |
|---|---|---|
| AV OFFICE manual (EN, 63 pages) | full text via `pdftotext` | VERIFIED read |
| AV OFFICE manual (FR) | not read; assumed identical to the EN one | UNVERIFIED |
| AV OFFICE README / LISEZ-MOI, `.bat` installers | read | VERIFIED |
| AV OFFICE `resources/app` (Electron, built output) | `package.json`, `out/main`, `out/preload`, `index.html`, library names in the bundles | VERIFIED. Minified JS only, no TypeScript sources |
| `DEMO.avoffice` | JSON structure, key names, counts. Values not copied here | VERIFIED |
| I MISS CUE manual (EN, 13 pages) and the READMEs | read | VERIFIED |
| I MISS CUE FR manual | not read | UNVERIFIED |
| Smode bridge note (`Pont Smode`) | header, function list, route list | PARTIALLY VERIFIED (skimmed, not audited line by line) |
| I MISS CUE installer `.exe` / `.dmg` | not opened | NOT RUN. No source of the app is in the zip |

Do not commit the zips, the `.exe`, `.dmg` or `DEMO.avoffice`. The demo holds IP plans and
device names that look like a real rig.

## 1. AV OFFICE

Electron 45.5 app (Windows installer via `.bat`, plus a macOS `.dmg`, version 0.1.0),
React front end using React Flow for the diagram and ExcelJS for export, Chromium
`printToPDF` for the PDF. Offline, French and English, fully local. Main process is small:
save and open `.avoffice`, save bytes, export PDF, show in folder, and a
`library-overrides.json` file in the user data folder that holds the user's own library
additions across projects. Unsigned. No network code seen in the main process.

### 1.1 Feature list (from the manual)

- **Project**: one `.avoffice` file, undo/redo, autosave and restore, locks per area
  (diagram, racks, structure, data, power, pixel maps, CAD, single device or part).
- **Diagram**: device library by category with product lines and models (Analog Way, Barco,
  Pixelhue, Blackmagic, Lightware, Sony cameras, disguise, Hippotizer, Smode, Pandoras Box,
  Theatrixx, Folsom, AJA and others), typed ports, connection rules (out to in, same cable
  family only, adapters added to the gear list), cards per processor slot, matrix routing
  with resolution inheritance, groups, a generic device with user-defined connectors.
  Sub-diagrams built from MASTER: VIDEO, NETWORK, SYNCHRO, AUDIO/TIMECODE, USB, POWER.
- **Racks**: rack builder (RU, 1 to 3 bays), drag with RU highlighting, half/third/quarter
  width devices, stacking racks, distros and UPS in own cases, patching from the rear view,
  rear panel editor, front/rear colour drawings.
- **LED screens**: tile catalog, screens with tile removal and sections, bumpers, floor
  frames, DATA runs per processor port (with percent load and backups), POWER runs per
  Socapex circuit (120/208 V, load), pixel map canvases with PNG export (ID, DATA, COLORBAR),
  weight and power table.
- **CAD**: several CADs per project, truss, rigging, slings, chain hoists, risers, stage, racks,
  projectors and cameras with lens cones, curved screens, groundstack, wind brace, floor
  guide, measuring, saved assemblies, 4 views plus 8 perspective angles, chain-hoist weight
  per group (with an "estimate only, engineer must approve" warning).
- **Gear list**: auto-counted from diagram, racks, LED, CAD; sections; spares; automatic fibre
  lines by connector and mode; licences; case assignment (`3`, `1-20`, `1:60, 2:60`),
  cases view with weights and labels, racks as cases, LED tile cases by model, spare-cable
  case at 5 or 10 percent, deliveries by date and address, prepared check box, PDF and Excel.
- **Bundles**: cables of one length taped together, colour coded, listed and counted, and a
  3D bundle path measuring tool in the CAD (points with height, slack 10 percent default,
  rounded up to an existing cable length).
- **IP list**: columns per network and subnet, two-way sync with the diagram, duplicate
  detection.
- **Export**: one PDF of the whole project (title, sub-diagrams, patch sheet, gear list, racks,
  LED, CAD, IP list); Excel; pixel map PNGs.
- **Library**: about 20 categories (see manual section 15) and image-processor card tables
  (section 16).

### 1.2 File format: `.avoffice`

Plain UTF-8 JSON, `version: 1`. Top-level keys (VERIFIED from the demo):
`info` (name, department, date, venue, client, version, author), `sections`, `nodes`
(React Flow nodes: `id`, `position`, `data{libraryId, label, section, ports{portId:{ip, name,
resolution}}}`), `edges` (`source/sourceHandle/target/targetHandle`), `manualItems`,
`overrides`, `lineState`, `cases`, `deliveries`, `racks` (`units`, `slots[{nodeId,row}]`),
`screens` (tile id, cols, rows, removed tiles, `data` per tile `{proc, port, order}`, `power`,
`bumpers`, `extraLbs`), `ledProcs`, `ledVolts`, `ledSocas`, `ledSocaVolts`, `pixelCanvases`
(`kind` input/output, size, placements), `networks` (`name`, `prefix`), `manualIps`, `ipOrder`,
`cads[]` (`objects[]` with `type`, `pos` in mm, `rot`; `dims`, `unit`, `grid`), `ledLock`,
`rackLock`, `planGrid`.

Facts relevant to an importer:
- Devices reference a built-in `libraryId` (for example `srv-a6000`). The library itself is
  inside the app bundle, not in the file. An importer needs its own table mapping those ids to
  StageBay equipment, or it keeps them as opaque labelled generic devices.
- CAD positions are in millimetres; screens position is in the same unit (`x: -14500`).
- Cables are edges between port ids, with no length. Lengths come only from the bundle tool or
  from the gear list defaults.

## 2. I MISS CUE

A small cue-list controller, version 1.0.0, Windows installer and macOS `.dmg`, French and
English manuals, about 60 MB. One GO button starts clips, timelines and effects in other
software. No source is in the zip, so this section comes from the manual and the Smode bridge.

### 2.1 Feature list

- **Servers** (outputs): Smode (HTTP bridge on 8081, Ultimate/Studio HTTP server on 8080,
  or OSC 9000), Resolume Arena (REST/webserver 8080 plus OSC 7000 backup), DMX over Art-Net
  (6454, universe selectable), any software over OSC (8000). A built-in SIMULATION server.
  Per-server light: green online, red not answering.
- **Browsing**: the app reads Smode parameters, banks, main timelines and markers, and
  Resolume layers, clips, columns. Cues follow renames and moves in Resolume. A deleted clip
  shows NOT FOUND and starts nothing.
- **Cue building**: drag an element into the list. A cue can hold several elements. Timeline
  columns are executors that play one timeline at a time. ON, OFF or a value per element.
  What is not written keeps going.
- **Cue types**: normal, GO TO (loops), Countdown (waits a duration or clock time, needs a GO
  to arm), Link (next cue starts when the clip or timeline ends), four emergency macros F1 to
  F4.
- **Run**: GO (Space, or a global key F13 to F24 for USB pedal, Stream Deck or one-button
  keyboard), BACK, GO TO cue, PANIC (pause timelines and stop follow-ons), STOP ALL, set next
  without starting, "jump restores state as if earlier cues had played", remaining time of
  running clips with a red pulse in the last 10 seconds, show clock and countdown.
- **Art-Net**: Resolume column triggers (one channel per column), DMX lights (channel values
  and fade time, ON sends, OFF zeroes), whole universe is sent once used.
- **OSC**: user-defined commands with an address, an ON value and an optional OFF value,
  ranges (`/scene/#/go`).
- **Files**: show as `.json`, old lists archived automatically, printable PDF cue sheet,
  error log in the user data folder.
- **Network guidance**: fixed IPs, cable not Wi-Fi, firewall rules, no passwords on bridge or
  Resolume webserver, "send only, opens no port".

### 2.2 Smode bridge

A Python script (bridge version 16) that runs inside Smode Community and imitates the HTTP API
of the editions that have an HTTP server. It reads the project tree every 10 seconds, uses a
non-blocking socket in the main thread, binds to 127.0.0.1 by default, and has routes under
`/api/live/` (`softwareVersion`, `status`, `contents`) plus debug routes under `/api/debug/`.
It can bind 0.0.0.0 for a remote I MISS CUE, with no authentication. It is Mubeen's own
code and is only copied into Smode by the user. Not run here.

## 3. Mapping against StageBay

StageBay state is read from `origin/main` at 839215a: crates `signalflow`, `gear`,
`labels`, `ledwall`, `showctl`, `timing`, `audio`, `equipment`, `gdtf`, `mvr`, `showplayer`,
`showfile`, `cad`, `export`, plus the Rust/Leptos UI in `apps/desktop-ui`.

Legend: HAVE = exists and merged. PART = partly. MISSING = nothing found by search.
This is a code and docs search, not a run of the app.

### 3.1 AV OFFICE

| AV OFFICE feature | StageBay | Notes |
|---|---|---|
| Cable takeoff from a drawing, measured lengths | HAVE (the original CablePath module) | AV OFFICE has no measured takeoff. It uses a bundle path tool in its own 3D CAD. StageBay is stronger here |
| Signal flow diagram, typed ports, connection rules | PART | `signalflow` has devices, links, signal type and length limits. No port-level model, no library of real devices, no auto sub-diagrams |
| Equipment with modules and ports, patch list | HAVE (`gear`, PR 179 and later) | Closest to the AV OFFICE diagram data model, no drawing surface yet |
| Device library with models and real port maps | MISSING for video gear | `equipment` imports GDTF fixtures. No video processors, servers, cameras |
| Cards per processor slot | MISSING | |
| Matrix routing with resolution inheritance | MISSING | |
| Rack builder, RU placement, front/rear drawing | MISSING | `rack` hits in the code are takeoff/rack names, not a rack planner |
| Rack patching and rear panel editor | MISSING | |
| LED screens: DATA, POWER, pixel maps, weight/power | HAVE (`ledwall`, ledwalltool port) | Has pixel map SVG, cable schedule, BOM, checks. AV OFFICE adds sections, bumpers, floor frames, curved screens, backups, Socapex load per distro, ID/DATA/COLORBAR PNG per canvas. Compare with `ledwalltool-parity-matrix` before building |
| Rigging CAD (truss, hoists, risers, lens cones) | MISSING | StageBay `cad` is the DWG/DXF reader for takeoff, not a rigging designer. No hoist weight, no lens cones |
| Gear list from all tabs | PART | Pull list and `ledwall` BOM exist. No unified list that merges diagram, racks, LED, CAD |
| Cases, racks as cases, tile cases, spare case, labels | MISSING | `labels` is cable labels only |
| Deliveries by date and address | MISSING | |
| Bundles (same-length multi-cable) | MISSING | Closest is cable joining (ADR-0003). Bundle is a different concept |
| IP list by network with duplicate detection | MISSING | No IP model found |
| Whole-project PDF and Excel export | PART | `export` has CSV, XLSX, PDF for takeoff, labels, LED |
| Locks per area | MISSING | `showfile` has ownership and revisions, which is a different, stronger idea |
| FR/EN | HAVE | |
| Single `.avoffice` JSON file | n/a | StageBay uses a project store plus a unified show file (ADR-0010) |

### 3.2 I MISS CUE

| I MISS CUE feature | StageBay | Notes |
|---|---|---|
| Cue list with GO engine | HAVE (`showctl` Cues page) | Pre-wait, auto-continue, auto-follow, panic, disarm, standby |
| Run-of-show durations and clock | HAVE (`timing`) | |
| Art-Net and sACN output, channels, fades, patch | HAVE (`showctl`, `dmxout`) | StageBay also has sACN and GDTF/MVR import |
| OSC send and receive | HAVE (`showctl::osc`, `oscin`) | Check against the I MISS CUE command model: ranges, ON/OFF values |
| Media playback cue list | HAVE (Flashback inside, `showplayer`, ADR-0012) | Two separate cue lists exist already: the open question in the show control notes |
| Smode control | MISSING | `smode` appears only in LED text. No bridge client |
| Resolume REST control with live clip browsing | MISSING | Resolume appears only in research docs. No client |
| Server browser with online light and drag-to-cue | MISSING | |
| Cue follows renamed or moved clips, NOT FOUND state | MISSING | Needs the browse model |
| GO TO, Countdown, Link, macros F1-F4 | PART | Auto-follow and continue exist. Loop, countdown arm and macros: verify |
| Global GO key F13 to F24, pedal | PART | Flashback has a blackout key, global hook NOT RUN on Windows, macOS NOT RUN |
| BACK with state restore, jump with state restore | MISSING | `has_played` exists. No rebuild of state |
| Remaining time per running clip | PART | `running()` returns a RunView. Needs a duration source from the server |
| Printable cue sheet PDF | MISSING | |
| Previous list archive | PART | StageBay has backups and revisions |
| Simulation server | MISSING | Useful for tests too |

## 4. Proposed integration (PROPOSED, awaiting Mubeen)

Principle: StageBay is the single project database. Both apps become departments inside it,
not embedded apps. Neither app's code is reused unless Mubeen confirms he owns it and wants
that, because the AV OFFICE sources are not in the zip (minified build only) and the I MISS
CUE app is binary only.

### Phase A. Import so nothing is lost (smallest, safe)
1. `.avoffice` importer behind an adapter (ADR-0013 style). Parse to a staged diff. Map
   devices to `gear` items with ports, LED screens to `ledwall`, IP addresses to a new IP
   model, racks to a new rack model. Unknown `libraryId` stays as a labelled generic item
   with its raw id preserved. Raw JSON kept as the original (project rule).
2. I MISS CUE show `.json` importer to the Cues page. Needs a sample show file from Mubeen
   (none in the zip).

### Phase B. Departments that do not exist yet
1. **Docs / IP**: IP list per network with duplicate detection, fed by `gear` ports.
2. **Racks**: rack planner (RU, widths, front/rear SVG), driven by `gear`.
3. **Gear list and cases**: one merged gear list (takeoff, gear, LED BOM, later rigging),
   case assignment, deliveries, spare percent, PDF and XLSX through `export`.
4. **Video library**: curated device library (processors, servers, cameras) as data, with
   source references. Check the vendor's published port data first. AV OFFICE itself says some
   Smode and Pandoras Box rear panels are "to be confirmed".
5. **Rigging**: a later, separate ADR. It touches safety. Any weight output must carry
   the same "estimate, engineer approval" notice and be deterministic and traceable.

### Phase C. Show control (Run of show / Media server)
1. Server adapters in `showctl`: Resolume REST and OSC, Smode HTTP and OSC, with browse
   models and a SIMULATION server. Network outputs OFF at every start and local network only,
   as already required for StageBay output.
2. Cue types GO TO, Countdown, macros, BACK with state restore.
3. Decide the single cue list question (StageBay Cues versus the media show list).
4. Smode bridge: ship as a documented script the user copies, or drop it if Smode Ultimate
   is the target. Needs Mubeen's call.

### Risks to settle first
- Licensing and ownership of the library data in AV OFFICE (device port maps from
  manufacturer sheets and photos).
- The Smode bridge and Resolume webserver have no authentication. StageBay must keep
  its output switches and show-network warnings.
- Two cue lists already exist. A third (from I MISS CUE) must not appear.
- StageBay's public repo: no client data, no demo file, no binaries.

## 5. Questions for Mubeen

1. "This is what I wanted to do": do you mean (a) fold both apps into StageBay as
   departments and retire them, (b) keep them separate and make StageBay read and write
   their files, or (c) use them as the spec for the Show Control and Documentation departments
   only?
2. Do you own the AV OFFICE sources, and can I have them (TypeScript, library data), or
   should I rebuild from the manual and the `.avoffice` format?
3. Same for I MISS CUE: is there a source or a sample show `.json`?
4. Priority order: Documentation (diagram, racks, IP, gear list, cases) first, or show
   control (Smode, Resolume) first?
5. Is Smode Community the target, or Ultimate? That decides whether the bridge is needed.
6. Is the rigging CAD (truss, hoists, weights) in scope for StageBay, given the safety
   disclaimer it needs?
7. Should the `.avoffice` DEMO be turned into a sanitised synthetic fixture for the
   importer tests?
