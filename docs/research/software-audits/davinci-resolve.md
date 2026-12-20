# DaVinci Resolve (Blackmagic Design): software audit

Date: 2026-12-20. Owner: GIDEON (assembly thread). Status: PROPOSED. Role in StageBay: **primary UI/UX reference** (spec 21.1), not a feature source. Feature rows: `../feature-matrix/davinci-resolve.csv`.

Evidence: **Documentation verified** from the DaVinci Resolve 21 Reference Manual (PDF, 4,444 pages, created 2026-07-09, read as extracted text) and the Blackmagic product page. **Hands-on tested: none** (no Resolve install in the research container). **Source-code verified: none** (proprietary).

## A. Interface

- **Page architecture.** One window, one project, separate "pages" for each task: Media, Cut, Edit, Fusion, Color, Fairlight, Deliver (v21 adds a Photo page on the product page). A page bar switches pages, can be minimized, individual pages can be hidden, and pages have keyboard shortcuts [1: ch.1 contents].
- **Project Manager first.** On launch the Project Manager lists the logged-in user's projects, with a project library sidebar; double-click opens, "New Project" creates [1: ch.1].
- **Per-login preferences.** Since Resolve 16 preferences and settings are per login account, split into system, user and project levels [1: ch.1].
- **Layouts.** Workspace > Layout Presets saves, recalls, exports and imports whole screen layouts. Workspace > Dual Screen > On gives a second-screen layout for the Media, Edit, Color and Fairlight pages; the second screen can be resized but not reorganized; a single ultra-wide display can emulate two screens; a Full Screen Timeline option exists [1: ch.2].
- **Inspector.** Context-sensitive property panel; half-height (more timeline) or full-height (more controls) [1: ch.2].
- **Shortcuts.** A Keyboard Customization window assigns shortcuts; layout presets also appear there [1: ch.2].
- **Console.** A Console with a command entry field for scripting exists in the Fusion page; external scripting is a separate preference [1].
- Not read: drag-and-drop rules, multi-selection rules, context menus, hover behaviours. Marked Not yet verified.

## B. Functional workflow reconstruction (from the manual's own sequence)

1. Open Project Manager, create or import a project (`.drp`).
2. Media page: browse storage, import into the Media Pool, organize in bins, edit metadata.
3. Cut or Edit page: place clips on the timeline, review in viewers, use the Edit Index.
4. Fusion or Color or Fairlight: effects, grade, audio mix.
5. Deliver page: render queue and export.
Resolve integrates these without exporting between pages, which is its main design claim [1: ch.1 intro].

**StageBay mapping (PROPOSED).** Project, System Design, Cable Path, Video and LED, Documentation and similar workspaces on a bottom bar are the same idea. The Media Pool maps to a shared asset library. The Deliver page maps to the report and export queue.

## C. Technical architecture (what is public)

- Project libraries sit in a PostgreSQL database installed with Resolve; libraries can be disconnected and reconnected, not deleted from the UI [1: ch.3].
- Blackmagic Cloud Project Server and collaboration chapters exist; multiple artists can work on one timeline at once [1: ch.1, ch.191, ch.196 titles].
- Resolve exchanges projects as `.drp`, bins as `.drb`, timelines as `.drt`, plus XML, AAF and EDL with other tools [1].
- Languages, renderers, GPU use and threading model are **Not yet verified**: the manual describes use, not internals.

## D. Algorithms

Not applicable to StageBay's calculation core. Colour and media engines are out of scope and no StageBay length depends on them.

## E. File formats

`.drp`, `.drb`, `.drt` are Resolve's own containers. Their internals were **not inspected**. StageBay will not import or export them; interchange would go through open formats if ever needed.

## F. Licensing and limits

- Free edition and paid Studio edition; Mac, Windows and Linux (product page) [2]. External scripting and Workflow Integration plugins are **Studio only** [1].
- EULA text not read. No Resolve code, icons or text are reused. The design philosophy (not the look) is adapted, as spec 21.1 says.

## G. What Resolve does poorly for AV engineering (PROPOSED analysis, not evidence of defects)

- It has no model of equipment, ports or cable length, so nothing in it can answer "does this signal path reach"; StageBay's one project database does.
- Second-screen layout cannot be reorganized (only resized) [1: ch.2]; StageBay can offer fully dockable panels per workspace.
- Scripting and integrations are gated to the paid edition [1]; StageBay's own integration layer should work in the free app.

## H. Integration assessment

No runtime integration is planned. Interop is **Reference only**. Optional later: export edit lists for run-of-show video as EDL (open format) if Mubeen asks. Not Started.

## I. Evidence ledger and gaps

Statements come from [1] (manual text) and [2] (product page: pages, free versus Studio, platforms). Not read: chapters on Fusion, Color, Fairlight, workflow integration SDK text, scripting API README (shipped inside the application, so it needs an install). Next step if wanted: install Resolve free edition on the PC and record the layout and shortcut behaviour as **Hands-on tested**.

## Sources

1. DaVinci Resolve 21 Reference Manual, https://documents.blackmagicdesign.com/UserManuals/DaVinci_Resolve_21_Reference_Manual.pdf (PDF info date 2026-07-09).
2. DaVinci Resolve product page, https://www.blackmagicdesign.com/products/davinciresolve.
