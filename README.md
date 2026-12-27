<div align="center">

<img src="assets/brand/stagebay-logo.svg" width="180" alt="StageBay logo">

<img src="assets/brand/stagebay-readme-banner.svg" width="100%" alt="StageBay — AV production engineering">

<h1>StageBay</h1>

<p><strong>One production. One connected workspace. From the drawing to showtime.</strong></p>

<p>
  StageBay is a local-first desktop environment for audiovisual production engineering.
  It connects drawing-based cable takeoff, project intake, equipment planning, signal-flow
  and LED-wall design, media cues, show preparation, pre-show checks and delivery.
</p>

[![Rust](https://img.shields.io/badge/Rust-2024%20Edition-111827?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Tauri](https://img.shields.io/badge/Tauri-2-24C8D8?style=for-the-badge&logo=tauri&logoColor=111827)](https://tauri.app/)
[![Leptos](https://img.shields.io/badge/Leptos-0.8-EF3939?style=for-the-badge)](https://leptos.dev/)
[![SQLite](https://img.shields.io/badge/SQLite-local%20storage-003B57?style=for-the-badge&logo=sqlite&logoColor=white)](https://sqlite.org/)
[![Status](https://img.shields.io/badge/status-active%20development-55D6BE?style=for-the-badge)](#project-status)

**English** · [Français](docs/readme/README.fr.md)

[The idea](#the-stagebay-idea) · [Explore the workspace](#the-stagebay-workspace) · [Capabilities](#capability-guide) · [Workflow](#from-first-drawing-to-showtime) · [Architecture](#under-the-hood) · [Build](#build-from-source) · [Roadmap](#project-status)

</div>

---

## The StageBay idea

An AV production is not a collection of unrelated spreadsheets. It is a system of connected decisions.

A drawing describes physical routes. A pull sheet describes equipment requirements. An inventory describes what is available. A signal plan describes how devices connect. A schedule describes when the system is used. Changes in one place can affect several others.

StageBay is being built around that reality. It brings the major disciplines of AV production engineering into one connected desktop environment, from project setup and drawing review to system design, show preparation, validation, production records and delivery.

Cable routing and takeoff are important capabilities within StageBay, alongside signal flow, video and LED planning, audio, network, inventory, show timing and operational workflows. They are part of the wider platform, not the definition of the product.

The ambition is straightforward:

- **Design with context.** Keep drawings, devices, cables, schedules and project records connected.
- **Measure with evidence.** Make units, geometry, allowances and calculation rules visible.
- **Find problems before load-in.** Surface missing information, mismatches and unresolved decisions while there is still time to act.
- **Create useful production documents.** Turn reviewed project data into takeoffs, pull lists, labels, reports and exports.
- **Keep the operator in control.** Imports are reviewed, changes are explicit and show-control output is opt-in.
- **Work locally.** Keep project files and core engineering workflows on the workstation rather than depending on a hosted service.

StageBay is not presented as a finished, production-certified suite. It is an actively developed platform, and the status of each capability is called out below.


## Screenshots

Captured from a real StageBay window running on a synthetic demo project (no client data).

<table>
  <tr>
    <td width="50%"><img src="docs/images/readme/01-cablepath-takeoff-manager.png" width="100%" alt="StageBay cable takeoff screenshot"><br><strong>CABLE TAKEOFF</strong><br><sub>Every cable with measured route, slack rule, reel plan and sheet length.</sub></td>
    <td width="50%"><img src="docs/images/readme/02-project-validation.png" width="100%" alt="StageBay validation screenshot"><br><strong>VALIDATION</strong><br><sub>Findings stay visible until they are fixed or signed off.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/readme/03-ledwall-2d-map.png" width="100%" alt="StageBay led wall · 2d map screenshot"><br><strong>LED WALL · 2D MAP</strong><br><sub>Panel layout, data runs and circuits on one canvas.</sub></td>
    <td width="50%"><img src="docs/images/readme/04-ledwall-power-map.png" width="100%" alt="StageBay led wall · power screenshot"><br><strong>LED WALL · POWER</strong><br><sub>Power circuits and load per run.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/readme/05-ledwall-3d-view.png" width="100%" alt="StageBay led wall · 3d view screenshot"><br><strong>LED WALL · 3D VIEW</strong><br><sub>Walls placed in space with position and rotation.</sub></td>
    <td width="50%"><img src="docs/images/readme/06-ledwall-processor-map.png" width="100%" alt="StageBay led wall · processor map screenshot"><br><strong>LED WALL · PROCESSOR MAP</strong><br><sub>Which processor drives which part of the canvas.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/readme/07-ledwall-resources.png" width="100%" alt="StageBay led wall · resources screenshot"><br><strong>LED WALL · RESOURCES</strong><br><sub>Panels, pixels, weight, power and data totals.</sub></td>
    <td width="50%"><img src="docs/images/readme/08-mediaserver-cue-list.png" width="100%" alt="StageBay media server · cue list screenshot"><br><strong>MEDIA SERVER · CUE LIST</strong><br><sub>Audio, video, image, wait and control cues in one list.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/readme/09-mediaserver-cue-inspector.png" width="100%" alt="StageBay media server · inspector screenshot"><br><strong>MEDIA SERVER · INSPECTOR</strong><br><sub>Per-cue levels, fades, output and effects.</sub></td>
    <td width="50%"><img src="docs/images/readme/10-mediaserver-player.png" width="100%" alt="StageBay media server · player screenshot"><br><strong>MEDIA SERVER · PLAYER</strong><br><sub>The built-in player runs the media cues.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/readme/11-audio-mixer.png" width="100%" alt="StageBay audio · mixer screenshot"><br><strong>AUDIO · MIXER</strong><br><sub>Channel strips with gain, phantom power and mutes.</sub></td>
    <td width="50%"><img src="docs/images/readme/12-audio-processing.png" width="100%" alt="StageBay audio · processing screenshot"><br><strong>AUDIO · PROCESSING</strong><br><sub>Processing per channel.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/readme/13-lighting-plot.png" width="100%" alt="StageBay lighting · plot screenshot"><br><strong>LIGHTING · PLOT</strong><br><sub>Fixtures patched and placed on the plan.</sub></td>
    <td width="50%"><img src="docs/images/readme/14-runofshow-cues.png" width="100%" alt="StageBay run of show · cues screenshot"><br><strong>RUN OF SHOW · CUES</strong><br><sub>Cue list with timing and show control.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/readme/15-runofshow-live.png" width="100%" alt="StageBay run of show · live screenshot"><br><strong>RUN OF SHOW · LIVE</strong><br><sub>GO, Next and the cue list in a focused operating view.</sub></td>
    <td width="50%"><img src="docs/images/readme/16-rack-elevation.png" width="100%" alt="StageBay documentation · racks screenshot"><br><strong>DOCUMENTATION · RACKS</strong><br><sub>Rack elevations with devices placed by U.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/readme/17-network-ip-plan.png" width="100%" alt="StageBay network · ip plan screenshot"><br><strong>NETWORK · IP PLAN</strong><br><sub>Networks and addresses for every device.</sub></td>
    <td width="50%"><img src="docs/images/readme/18-rigging-optics.png" width="100%" alt="StageBay rigging · optics screenshot"><br><strong>RIGGING · OPTICS</strong><br><sub>Throw distance, ratio and image size for projectors.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/readme/19-system-design.png" width="100%" alt="StageBay system design screenshot"><br><strong>SYSTEM DESIGN</strong><br><sub>Devices, signal types and links.</sub></td>
    <td width="50%"><img src="docs/images/readme/20-command-palette.png" width="100%" alt="StageBay command palette screenshot"><br><strong>COMMAND PALETTE</strong><br><sub>Every action one keystroke away.</sub></td>
  </tr>
</table>


## See StageBay in motion

The diagrams below are **animated product illustrations**, not screenshots or claims of finished UI. They show how the major engineering workflows fit together.

<div align="center">
  <img src="assets/animations/cable-path.svg" width="100%" alt="Animated illustration of a cable route traced from source through patch and rack to destination">
  <p><strong>CABLE PATH</strong> · Drawings become measured routes and actionable cable requirements.</p>
  <img src="assets/animations/signal-flow.svg" width="100%" alt="Animated signal-flow illustration connecting source, processing, distribution and destination">
  <p><strong>SIGNAL FLOW</strong> · Model devices, signal types, connections and validation limits.</p>
  <img src="assets/animations/video-led.svg" width="100%" alt="Animated LED wall planning illustration showing display geometry and data and power planning">
  <p><strong>VIDEO &amp; LED</strong> · Organise wall geometry, processor context and infrastructure planning.</p>
  <img src="assets/animations/showtime.svg" width="100%" alt="Animated run-of-show cue list and GO control illustration">
  <p><strong>SHOWTIME</strong> · Prepare cue timing and a focused live-operating view.</p>
</div>


## Product workspace previews

These are **repo-owned SVG interface concept illustrations** created to communicate a possible information hierarchy and workflow. They are not captured screenshots of a running StageBay build, and they do not claim that every depicted control is implemented.

<div align="center">
  <img src="docs/screenshots/command-center-concept.svg" width="100%" alt="Synthetic StageBay command-centre concept preview">
  <p><strong>COMMAND CENTRE</strong> · Project overview and operational status.</p>
</div>

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/plan-workspace-concept.svg" width="100%" alt="Synthetic drawing workspace concept"><br><strong>DRAWING WORKSPACE</strong><br><sub>Plan context and engineering workspace.</sub></td>
    <td width="50%"><img src="docs/screenshots/plan-tracing-concept.svg" width="100%" alt="Synthetic cable route tracing concept"><br><strong>ROUTE TRACING</strong><br><sub>Measured paths and route-level detail.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/pullsheet-review-concept.svg" width="100%" alt="Synthetic pull-sheet import review concept"><br><strong>PULL-SHEET REVIEW</strong><br><sub>Preview, map and review imported source lines.</sub></td>
    <td width="50%"><img src="docs/screenshots/takeoff-reconciliation-concept.svg" width="100%" alt="Synthetic takeoff reconciliation concept"><br><strong>TAKEOFF RECONCILIATION</strong><br><sub>Compare traced requirements with source data.</sub></td>
  </tr>
</table>

## Engineering diagrams

The diagrams below describe the intended product workflows and local architecture. They are explanatory diagrams, not implementation-completeness claims.

<div align="center">
  <img src="assets/diagrams/production-pipeline.svg" width="100%" alt="StageBay production engineering pipeline diagram">
  <p><strong>FROM SOURCE TO DELIVERY</strong> · A connected, reviewable production workflow.</p>
  <img src="assets/diagrams/validation-loop.svg" width="100%" alt="StageBay validation and operator review loop">
  <p><strong>VALIDATE, REVIEW, REVALIDATE</strong> · Findings remain visible until addressed or dispositioned.</p>
  <img src="assets/diagrams/local-architecture.svg" width="100%" alt="StageBay local-first desktop architecture diagram">
  <p><strong>LOCAL-FIRST ARCHITECTURE</strong> · Desktop UI, Rust services and local project data.</p>
</div>

## The StageBay workspace

StageBay is organised around a project and a set of specialised workspaces. The intention is to let a technical team move from planning to verification without losing the project context.

| Workspace | Purpose |
|---|---|
| **Projects** | Create, open and manage production projects, their metadata, drawings and saved state. |
| **Drawings** | Inspect CAD geometry, layers and drawing objects; establish scale and trace physical routes. |
| **Cable Path** | Build measured cable routes and convert them into a structured takeoff. |
| **Takeoff** | Review cable requirements, groups, totals, unresolved items and source-sheet reconciliation. |
| **Library** | Maintain cable definitions and reusable project cable information. |
| **Inventory** | Import stock information and compare required cable with available products and lengths. |
| **Validation** | Review findings, warnings, accepted decisions and project checks. |
| **Reports & Delivery** | Produce supported exports and operational lists from project data. |
| **Signal Flow** | Model devices, connections, signal types and cable-length constraints. |
| **Video & LED** | Plan LED walls, processors, canvases and related video infrastructure. |
| **Media Server** | Provides a dedicated workspace for media playback, playback preparation and show-media workflows as those capabilities are developed and validated. |
| **Audio** | Audio-system planning and console-control foundations, with the extent of the current UI clearly separated from future work. |
| **Network** | A home for network devices, switches, interfaces, addressing and topology planning. |
| **Documentation** | A destination for project documents, data sheets, previews and templates; not all document workflows are wired yet. |
| **Run of Show** | Organise cue order, estimated durations and calculated schedule times. |
| **Live** | Follow the current and next cue in a show-oriented live workspace. |

The application also includes desktop-oriented conveniences such as a command palette, keyboard shortcuts, adjustable panels, saved workspace layouts, language and typography preferences, project backup and restore.

> **Important distinction:** a workspace destination or visible concept is not proof that every planned tool inside it is complete. The capability guide below separates working foundations from partial, experimental and not-yet-built areas.

## Visual reference gallery and module examples

The reference gallery connects external AV and CAD workflows to concrete StageBay interface examples. It includes source-attributed images from NexCue, SpaceCrafter Studio, Meyer Sound and Autodesk Community, alongside original StageBay concept SVGs.

- [External reference gallery and attribution](docs/reference-images/README.md)
- [Show control / cue rundown example](docs/examples/reference-nexcue-show-control.svg)
- [Spatial plan / wayfinding example](docs/examples/reference-spacecrafter-spatial-plan.svg)
- [Audio processing / system documentation example](docs/examples/reference-meyersound-audio-processing.svg)
- [CAD drawing workspace example](docs/examples/reference-autodesk-cad-workspace.svg)

The external images are hotlinked from their publishers' sites, remain the property of those publishers, and require an internet connection; the app itself never loads them. They are shown for commentary and reference only, and will be removed on request of the rights holder. The local SVGs are original design studies, not captured screenshots or claims of implemented functionality.

## UI/UX direction

A module-by-module design blueprint is available in [`docs/design/UI-UX-RECOMMENDATIONS.md`](docs/design/UI-UX-RECOMMENDATIONS.md). It covers the recommended shell, information hierarchy, interaction patterns, safety states and priorities for every major StageBay workspace, including Projects, Drawings, Cable Path, Takeoff, Pull Sheets, Library, Inventory, Validation, Reports, Labels, Signal Flow, Video & LED, Audio, Network, Media Server, Documentation, Run of Show, Live and Production coordination.

The core design principle is to keep the engineering work visible: drawings remain central while routing, measurement provenance, validation and object details stay one action away. Imports and external outputs are reviewed before they are applied or armed.

## Capability guide

### 1. Project workspace and project lifecycle

A production project is the shared container for the work. The project model is intended to keep drawings, cable routes, inventory, signal-flow data, LED-wall plans, show information and production records associated with the same job.

Current foundations include:

- Create and open saved projects.
- Persist project state through a local SQLite-backed project store.
- Reopen the last project where supported by the desktop workflow.
- Save project changes through the desktop backend.
- Manage project backups.
- Restore a backup as a new project rather than silently overwriting the active project.
- Archive project data.
- Track project-level metadata such as client, event and project name.
- Drop supported pull sheets, plans and project documents into project intake for staged review.
- Apply schema migrations as the project model evolves.

**Status:** project persistence, storage and backup workflows are implemented in stages. Full lifecycle acceptance and every cross-module workflow still require validation.

### 2. Drawing and CAD workspace

The drawing workspace is the spatial foundation for cable planning. It is designed to make the drawing useful as engineering data, not just as a picture.

The intended workflow includes:

- Open supported DWG or DXF sources in the desktop application.
- Inspect drawing extents, layers and entities.
- Confirm drawing units instead of silently assuming a scale.
- Calibrate or establish measurement scale where required.
- Pan, zoom, select and inspect drawing objects.
- Trace cable paths against drawing geometry.
- Keep route geometry and source references available for review.
- Identify unsupported or unresolved drawing entities.
- Work across multiple drawings within a project as the workflow matures.
- Export supported annotated drawing information.

The established drawing-based cable-routing workflow is DXF-based. DWG support and the larger drawing viewer are still under validation. PDF drawing import is not currently an established capability.

**Status:** DXF ingestion and synthetic-fixture route tracing are the established foundation. Broader CAD compatibility, block transformations, complex entities and real-world drawing acceptance remain active engineering work.

### 3. Cable routing and measured takeoff

<img src="assets/animations/cable-path.svg" width="100%" alt="Cable Path animated workflow">

Cable Path is StageBay's drawing-based cable-routing and takeoff workspace. It turns physical routes into explicit cable requirements and connects those requirements to the wider project.

A route can carry information such as:

- A route identifier and source drawing context.
- The measured path geometry.
- The assigned cable type or family.
- Route grouping and takeoff categorisation.
- Explicit length allowances and joining rules where configured.
- A resolved or unresolved state.
- Findings that explain why a route cannot yet be counted as a reliable requirement.

The takeoff engine is designed to distinguish measured geometry from additional allowances. It should not silently invent a length when units, geometry or cable assignment are missing.

The workflow is intended to support:

- Multiple cable routes on a drawing.
- Cable type assignment.
- Shared or grouped route organisation.
- Cable-family-based calculations.
- Resolved totals and unresolved route visibility.
- Takeoff grouping and filtering.
- Group and regroup cables by department and category, including the built-in Sound / Son department.
- Route-to-drawing navigation.
- Reconciliation against imported pull-sheet lines.
- Export of supported takeoff data.

**Status:** this is the core workflow and the most established part of the product. Some advanced project-wide and multi-drawing behaviours remain under development.

### 4. Pull sheets and source reconciliation

Pull sheets are an important source of production requirements. StageBay is designed to import them through a staged process instead of immediately treating every imported row as correct.

The workflow includes:

1. Select a supported source file.
2. Inspect the imported content.
3. Identify or map the relevant columns.
4. Review parsed rows and any warnings.
5. Apply corrections where needed.
6. Compare the imported lines with traced cable routes.
7. Inspect matched, unmatched or unresolved information.

The reconciliation view is intended to answer practical questions:

- Does the drawing-based takeoff agree with the source pull sheet?
- Which source lines have corresponding traced routes?
- Which routes are not represented in the imported sheet?
- Which sheet lines have not been traced?
- Are there cable-type or length discrepancies?
- Which values were manually corrected?

Nothing should be silently changed simply because a comparison found a mismatch.

**Format notes:** spreadsheet reading is demonstrated with synthetic fixtures. Text-based PDF pull-sheet extraction is experimental. Scanned PDFs and OCR are not supported.

### 5. Cable library and inventory

The cable library provides reusable cable definitions. Inventory adds the question of what is actually available to fulfil the calculated requirements.

The model is intended to support:

- Cable types and families.
- Reusable cable definitions.
- Import and export of cable-library data where supported.
- Inventory and stock imports.
- Staged preview before applying imported stock.
- Product-to-cable-family association.
- Standard stock lengths.
- Required-versus-owned comparisons.
- Identification of stock shortages and unresolved product mappings.
- Pull-list generation from resolved takeoff requirements.

A critical distinction is maintained between **owned stock** and **reserved stock**. An inventory quantity does not automatically mean that equipment has been reserved for a specific show.

**Status:** cable library and stock-import foundations are implemented. Real inventory formats, broader product matching and end-to-end warehouse workflows need additional validation.

### 6. Validation and review

Validation is intended to make uncertainty visible before information is delivered to the crew.

Depending on the workflow, findings can include:

- Missing or unconfirmed drawing units.
- Unsupported drawing geometry.
- Routes without cable assignments.
- Unresolved cable lengths.
- Pull-sheet mismatches.
- Missing inventory associations.
- Signal connections that exceed configured length limits.
- Cue or schedule problems.
- Incomplete project information.

The review model includes findings, dispositions and history foundations. The long-term goal is to make it possible to understand what was flagged, what was reviewed, who accepted a warning and what changed.

**Status:** validation findings and review foundations exist. Complete approval history and consistent review coverage across every module remain in development.

### 7. Reports, exports and delivery

StageBay is intended to turn project data into usable production outputs rather than leaving it trapped in the application.

Supported or developing output paths include:

- CSV data exports.
- XLSX spreadsheet exports.
- PDF reports and documents for supported workflows.
- Annotated DXF output for supported drawing workflows.
- Cable pull lists.
- Cable label sheets.
- LED-wall planning exports.
- Project archive and backup files.

The exact export options depend on the module and its current implementation. A format appearing in the overall platform does not imply that every module can export to it.

**Status:** export foundations are implemented for supported workflows. Format-specific validation, layout polish and physical print checks remain outstanding in some areas.

### 8. Cable labels

Cable labels are derived from takeoff information so that the label output can remain connected to the route and cable data.

The model includes options such as:

- Label sheet configuration.
- Copies per cable.
- First available label number.
- Cable and route identifiers.
- Output to a PDF sheet.

**Status:** label data and PDF output are partial. Physical printer alignment and label-stock compatibility have not been verified.

### 9. Signal-flow design

<img src="assets/animations/signal-flow.svg" width="100%" alt="Signal Flow animated workflow">

Signal Flow moves beyond the physical cable route and describes what is connected to what.

The underlying model includes:

- Devices with identifiers and names.
- Source and destination devices.
- Signal types.
- Connection records.
- Cable association.
- Configurable cable-length limits.
- Findings when a connection exceeds its configured limit.

The larger vision is a project-level system-design workspace where technical teams can understand signal paths alongside the physical cable plan.

Potential future extensions include port-level connections, rack elevations, device templates, drag-and-drop diagrams and richer signal documentation.

**Status:** the device/link model and validation foundations are present. A complete visual system-design canvas and advanced port/rack workflows are not yet complete.

### 10. Video and LED-wall planning

<img src="assets/animations/video-led.svg" width="100%" alt="Video and LED animated planning workflow">

The LED-wall planning domain is intended to describe the physical and signal requirements of display systems.

The current model and UI work cover areas such as:

- LED wall records.
- Panel and wall configuration.
- Processor information.
- Data and power run planning.
- Planning checks and findings.
- Wall and processor inspection.
- Editable wall splits and presets, processor input mapping, 2D data and power maps, and 3D scene views.
- Automatic wiring options with a selectable starting corner and per-run limits.
- Distribution planning, slice summaries, resource totals and label workflows.
- Import of `.ledwall` project data (the format of the MIT-licensed ledwalltool; see Credits).
- CSV planning exports.

The wider direction includes more complete wall geometry, mapping, processor configuration, screen and equipment planning, labels and drawing integration.

**Status:** meaningful planning foundations and an inspector workflow exist, but the complete LED design and drawing toolset is still in progress. Imported project compatibility must be validated against real files.

### 11. Run of show, cues and Live

<img src="assets/animations/showtime.svg" width="100%" alt="Run of Show and Live animated workflow">

The timing and show-control foundations are intended to connect the production plan to the actual schedule.

The Run of Show model supports ordered cues, names, estimated durations, configurable start times, calculated cue timing and schedule progression.

The Live and Media Server workspaces now share the project's cue list and show runner. The Media Server workspace includes:

- Audio, video and image cues in an editable cue list.
- Cue-level media settings, levels, display options, audio/video effects and triggers where applicable.
- A built-in player with selectable outputs and a persistent player surface while navigating the workspace.
- Lower-third graphics and still-image cues, including PNG stills.
- Warnings when a selected picture output is not available in the player.
- Media-file existence checks before showtime.
- Go To and Back behaviour that stops the media player rather than leaving playback running unintentionally.

A separate **Live Operations** page provides read-only pre-show checks for the cue list. It can flag an empty cue list, no armed cues, duplicate cue numbers, invalid graphic cues and missing media files. It also summarises the project's LED walls and custom screens. Opening the page does not fire cues or change the show.

Show-control foundations also include lighting patch data, channel levels and fades, Art-Net and sACN packet construction, OSC foundations and opt-in local-network output.

**Status:** cue editing, the built-in media-player workflow and read-only pre-show checks are implemented in stages. Real console, lighting-network and hardware behaviour has not yet completed production acceptance. Do not treat protocol foundations as proof of compatibility with a particular device.

### 12. Audio and console foundations

The audio domain is being developed as a dedicated part of the wider AV workflow.

Current code foundations include an offline console-control model for the X32/M32 family, OSC message encoding, fader-law logic and channel-strip data.

The wider direction includes:

- Console and scene context.
- Channel strips.
- DCA groups.
- EQ and dynamics.
- Sends and buses.
- Mixer views.
- Meters and RTA.
- Networked audio-device context.

**Status:** the underlying offline model is present, while several of the richer console interaction surfaces are explicitly future work. Faders, mutes, solos and live metering are not represented as completed hardware-control features.

### 13. Network planning

The network workspace is intended to document the infrastructure that connects the AV system.

The Signal and Control Engine now has an initial NDI discovery reader and a source-to-destination route model. The current slice parses NDI service announcements supplied by the caller and checks route definitions; it does not open network sockets, establish media streams or prove that a source is live.

The broader network-planning information model includes:

- Network devices.
- Switches.
- Dante interfaces.
- Servers.
- IP addresses.
- VLANs.
- Physical and logical ports.
- Device status.
- Addressing plans.
- Network topology.

This is an important future connection between system design and deployment documentation: knowing which devices exist is useful, but knowing how they are addressed and connected is what makes a network plan actionable.

**Status:** NDI discovery parsing and route validation are early foundations. A complete network inventory, addressing plan, topology editor and live NDI transport are not yet implemented.

### 14. Media Server and show-media playback

The Media Server is now an implemented, evolving cue workspace rather than only a planned destination. It uses the project's cue list and shared show runner, with a built-in player for audio, video and image media. The cue inspector exposes media-specific settings and supported level, display, effects and trigger controls. Lower-third and still-image cues extend the show beyond conventional media files.

The player is hosted in a persistent surface so playback can survive workspace navigation. Output selection is per media cue, and the interface warns when a picture cue points to an output that the player does not provide. Live Operations adds a separate pre-show check for missing media files.

**Status:** meaningful cue editing and playback workflows are present. Codec coverage, long-duration reliability, external display behaviour, audio-device compatibility and real-show acceptance still need testing on target systems. This is not a claim of compatibility with every media format or output device.

### 15. Documentation and production records

Production documentation should be generated from the same information used to plan the system.

The project model is being extended toward:

- Department-oriented records.
- Structured production information.
- Change notices.
- Reports.
- Equipment and system documentation.
- Data sheets and document previews.
- Reusable templates.
- Project revisions and delivery records.

**Status:** project-record and department foundations exist. The complete document-management, template and end-to-end reporting experience remains in development.

### 16. GDTF and MVR interoperability

StageBay includes early readers for two lighting-related exchange formats:

- **GDTF** for fixture-type descriptions.
- **MVR** for exchanging structured stage and lighting data.

The goal is to make imported fixture and venue information useful to the wider project model instead of isolating it in a separate file.

**Status:** experimental reader foundations. Real-world interoperability, broad version coverage and complex production-file validation are not yet established.

### 17. Desktop experience and operator controls

The desktop application is intended to feel like an engineering workspace rather than a sequence of forms.

Current interface foundations include:

- A command palette.
- Keyboard shortcut support.
- Adjustable navigation and detail panels.
- Show/hide controls for workspace panels.
- Saved workspace layouts.
- Compact, standard and larger typography options.
- Interface language preferences.
- Project backup and restore surfaces.
- Drawing, inspector and takeoff navigation.
- Desktop-only capabilities where file-system access is required.

The browser demo uses synthetic data and does not have the same file access as the Tauri desktop application.

---

## From first drawing to showtime

The intended end-to-end production journey looks like this:

<div align="center">

<strong>PROJECT</strong> &nbsp; → &nbsp; <strong>DRAWINGS</strong> &nbsp; → &nbsp; <strong>DESIGN</strong> &nbsp; → &nbsp; <strong>VALIDATE</strong> &nbsp; → &nbsp; <strong>DELIVER</strong> &nbsp; → &nbsp; <strong>LIVE</strong>

</div>

| Stage | Engineering activity | StageBay workspace |
|---|---|---|
| **01 · Establish** | Create the project, identify the event and organise source information. | Projects |
| **02 · Understand** | Open drawings, inspect geometry, confirm units and establish scale. | Drawings |
| **03 · Measure** | Trace cable paths, assign cable types and build the takeoff. | Cable Routing / Takeoff |
| **04 · Reconcile** | Compare traced requirements with pull sheets and available stock. | Pull Sheets / Inventory |
| **05 · Design** | Develop signal-flow, video, LED and other system information. | Signal Flow / Video & LED / Audio / Network |
| **06 · Verify** | Review warnings, unresolved values, mismatches and project decisions. | Validation |
| **07 · Prepare** | Produce pull lists, labels, reports and project documentation. | Reports / Documentation / Delivery |
| **08 · Operate** | Follow cue timing and use the Live workspace; connect control only where validated. | Run of Show / Live |

This is the product direction, not a claim that every stage is already fully automated or production-ready.

## Under the hood

StageBay separates the desktop shell, user interface, application workflows, domain logic, persistence and file-format adapters. The objective is to keep engineering rules testable and independent from the interface.

```mermaid
flowchart TB
    subgraph INPUTS["PRODUCTION INPUTS"]
      CAD["CAD drawings"]
      SHEETS["Pull sheets"]
      STOCK["Cable libraries and inventory"]
      SHOW["Show and system data"]
    end

    subgraph ADAPTERS["LOCAL FILE ADAPTERS"]
      CADIN["CAD and geometry"]
      PULL["CSV / XLSX / ODS / text PDF"]
      IMPORT["Inventory and project imports"]
      OUTPUT["CSV / XLSX / PDF / DXF"]
    end

    subgraph CORE["STAGEBAY ENGINE"]
      PROJECT["Project workflows"]
      DOMAIN["Measurement and domain rules"]
      VALIDATE["Validation and reconciliation"]
      STORE[("SQLite project store")]
      MODULES["Signal flow · LED · Timing · Show control"]
    end

    subgraph APP["DESKTOP EXPERIENCE"]
      UI["Leptos interface · WebAssembly"]
      TAURI["Tauri desktop shell"]
    end

    CAD --> CADIN
    SHEETS --> PULL
    STOCK --> IMPORT
    SHOW --> PROJECT
    CADIN --> PROJECT
    PULL --> PROJECT
    IMPORT --> PROJECT
    PROJECT --> DOMAIN
    PROJECT --> VALIDATE
    PROJECT <--> STORE
    PROJECT <--> MODULES
    DOMAIN --> PROJECT
    VALIDATE --> PROJECT
    PROJECT --> OUTPUT
    PROJECT <--> UI
    UI <--> TAURI
```


<div align="center">
  <img src="assets/diagrams/local-architecture.svg" width="100%" alt="StageBay local-first architecture">
</div>

### Technology stack

| Layer | Technology |
|---|---|
| Core and application logic | Rust, 2024 edition |
| Desktop shell | Tauri 2 |
| User interface | Leptos 0.8 |
| Frontend target | WebAssembly |
| Project storage | SQLite |
| CAD and geometry | Dedicated Rust CAD and view crates |
| Spreadsheet reading | Rust spreadsheet adapters |
| Data exchange | CSV, XLSX, PDF and DXF adapters |
| Domain modules | Cable takeoff, inventory, signal flow, LED wall, timing, show control, audio, GDTF, MVR and project records |

### Repository structure

```text
StageBay/
├── apps/
│   ├── desktop-ui/          Leptos interface and WebAssembly frontend
│   └── desktop-tauri/       Tauri desktop application and native commands
├── crates/
│   ├── domain/              Units, measurement and core rules
│   ├── cad/                 CAD ingestion and drawing geometry
│   ├── view/                Drawing view and rendering support
│   ├── app-dto/             UI/backend data contracts
│   ├── app-core/            Application workflows and use cases
│   ├── project-store/       SQLite persistence and migrations
│   ├── pullsheet/           Pull-sheet parsing and reconciliation inputs
│   ├── inventory/           Cable library and stock models
│   ├── export/              Export adapters
│   ├── labels/              Cable label models and output
│   ├── signalflow/          Device, link and signal validation model
│   ├── ledwall/             LED wall planning model
│   ├── timing/              Run-of-show timing
│   ├── showctl/             Cue engine and local show-control foundations
│   ├── audio/               Offline audio-console model and OSC codec
│   ├── showfile/            Unified production show-file rules
│   ├── gdtf/                GDTF reader
│   └── mvr/                 MVR reader
├── fixtures/
│   └── synthetic/           Fabricated test drawings and source data
├── scripts/                 Synthetic fixture generators and end-to-end helpers
├── spikes/                  Early experiments, not part of the product
├── .github/workflows/       CI (manual trigger only)
├── docs/
│   ├── decisions/           Architecture decision records
│   ├── handoffs/            Implementation and verification notes
│   ├── screenshots/         Synthetic reference images
│   ├── third-party/         Licences and notices for bundled third-party material
│   ├── format-support-matrix.md
│   └── platforms.md
└── assets/
    └── brand/               StageBay identity assets
```

## Engineering principles

| Principle | How it shapes the product |
|---|---|
| **Measured, not guessed** | Missing units or unsupported geometry remain unresolved instead of becoming fabricated lengths. |
| **Explicit units** | Drawing and project units are confirmed and carried through calculations. |
| **Traceable results** | Source geometry, assignments and calculation rules remain distinguishable. |
| **Staged imports** | Imported information is previewed and reviewed before it is applied. |
| **No silent reconciliation** | A mismatch is a finding, not permission to overwrite source information. |
| **Deterministic core** | Domain calculations are separated from UI, storage and file parsing. |
| **Local-first by design** | Core project work does not depend on a hosted account or remote AI service. |
| **Operator-controlled output** | Network control is opt-in and disabled by default at startup. |
| **Evidence-led status** | Implemented, partial, experimental and planned capabilities are labelled separately. |

## Project status

**Active development.** StageBay is being developed as an integrated AV production engineering environment. Its project model and specialised workspaces are being connected and validated incrementally.

### Status legend

| Label | Meaning |
|---|---|
| **Core foundation** | A working implementation exists and is central to the current product. |
| **Implemented in stages** | The main model or workflow exists, but complete acceptance is outstanding. |
| **Partial** | Useful components exist, but the full workflow is not connected or complete. |
| **Experimental** | Early implementation; compatibility and real-world behaviour are not established. |
| **Planned / concept** | A workspace direction or future capability, not a completed feature. |

### Known limitations

- Synthetic fixtures remain the primary automated acceptance data. No customer drawings or pull sheets are committed.
- DXF is the established drawing workflow; broad DWG support and large-drawing acceptance remain under validation.
- Complex CAD entities, block transforms, xrefs and some coordinate-system cases are not fully supported.
- PDF drawing import is not implemented. Text-based PDF pull-sheet extraction is experimental; scanned PDFs are not supported.
- Spreadsheet and import evidence is based on synthetic fixtures, not a broad set of real production documents.
- Cable-label output still needs physical printer and stock alignment checks.
- Signal Flow is not yet a complete port-level, rack-elevation or drag-and-drop system-design canvas.
- LED-wall planning is not yet a complete design, mapping and drawing environment.
- Audio-console UI and live hardware control are not complete.
- Art-Net, sACN and OSC foundations require testing against real network devices and consoles.
- Network topology and addressing remain partial. NDI discovery and route validation are initial software foundations only; no live NDI media transport is claimed.
- Media Server cue editing, player integration and pre-show checks are implemented in stages, but broad codec, output-device and real-show acceptance remain outstanding.
- Live Operations checks are read-only preflight checks, not a guarantee that every cue or connected device will work during a show.
- GDTF and MVR readers are experimental and need real-world interoperability testing.
- Windows is the primary target. A complete current Windows acceptance pass is still required; macOS has not been validated. The CI workflow is manual-only, so no automated Windows or macOS run backs the main branch.

See the [format support matrix](docs/format-support-matrix.md) for format-level evidence and the [platform notes](docs/platforms.md) for platform validation.

### What comes next

1. Validate the drawing-to-takeoff workflow against authorised, sanitised real-world samples.
2. Improve CAD compatibility and multi-drawing project behaviour.
3. Strengthen source reconciliation, review history and project safety.
4. Connect signal-flow, LED, audio, network and show data through consistent project records.
5. Complete the production-document and delivery workflows.
6. Validate desktop behaviour and show-control integrations on real target equipment.

## Build from source

### Prerequisites

- Rust stable toolchain (2024 edition)
- `wasm32-unknown-unknown` target
- [Trunk 0.22](https://trunkrs.dev/)
- [Tauri CLI 2](https://tauri.app/)
- Platform build dependencies required by Tauri

### Run the checks

From the repository root:

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --no-fail-fast
```

### Run the browser demo

The browser build uses synthetic sample data and does not read local drawing files.

```bash
rustup target add wasm32-unknown-unknown
cargo install trunk --locked --version 0.22.0

cd apps/desktop-ui
trunk serve
```

### Build the desktop application

```bash
rustup target add wasm32-unknown-unknown
cargo install trunk --locked --version 0.22.0
cargo install tauri-cli --locked --version "^2"

cd apps/desktop-ui
trunk build --release --no-default-features --features tauri --config Trunk.toml

cd ../desktop-tauri
cargo tauri build
```

The desktop build uses the Tauri-backed application interface. Packaging, signing and platform-specific acceptance require separate validation.

## Data, privacy and network behaviour

StageBay is designed to run locally:

- Project data is stored in local project files and SQLite.
- Core workflows do not require a hosted account, cloud backend or AI service.
- Drawings and pull sheets do not need to be uploaded to a remote service.
- Optional show-control output uses the local network and is disabled by default at startup.
- Test fixtures are synthetic. Real production files should only be used when authorised and should not be committed.

This describes the architecture direction; it is not a claim that every module or platform has completed security and release acceptance.

## Technical documentation

- [CAD ingestion decision](docs/decisions/ADR-0001-cad-ingestion.md)
- [Desktop architecture decision](docs/decisions/ADR-0002-desktop-stack.md)
- [Project archive decision](docs/decisions/ADR-0007-project-archive.md)
- [Format support matrix](docs/format-support-matrix.md)
- [Platform validation notes](docs/platforms.md)
- [GDTF and MVR import decision](docs/decisions/ADR-0013-gdtf-mvr-import.md)
- [Third-party notices](docs/third-party/)

## Licensing

StageBay's own source and documentation are released under the [MIT licence](LICENSE). The licence covers StageBay's own work only. Third-party dependencies and imported reference formats retain their own licence terms; see [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md), the dependency manifests and [`docs/third-party/`](docs/third-party/).

### Credits and third-party material

| Material | Licence | Use in StageBay |
|---|---|---|
| [ledwalltool](https://github.com/samandrsn/ledwalltool) by Sam Anderson | MIT | Five demo `.ledwall` files used as unchanged test fixtures; cable-label and planning-check ideas. See [LICENSE](docs/third-party/ledwalltool-LICENSE.txt) and [notes](docs/third-party/ledwalltool-samples.md). |
| pygdtf / python-mvr | MIT | Behaviour reference for the Rust GDTF and MVR readers. See [notice](docs/third-party/pygdtf-NOTICE.md). |
| Source Sans 3, Inter, JetBrains Mono | SIL OFL 1.1 | Bundled fonts; licence texts sit beside the font files. |

StageBay's product and interface research draws on established AV, media, show-control, CAD, audio, lighting and production tools, including OfficeAV, I Miss My Cue, QLab, Resolume, PlaybackPro, DaVinci Resolve, GearConnect, AutoCAD, Vectorworks, Companion, OBS Studio, Dante Controller, Ableton Live, Mixing Station, MadMapper, TouchDesigner and LED Wall Tool. These products are independent references; StageBay does not claim affiliation, endorsement, compatibility or copied implementation.

---

<div align="center">

**From the first line on the drawing to the final cue: make every production decision visible.**

<sub>StageBay · AV production engineering · PrometheusFoundry</sub>

</div>
