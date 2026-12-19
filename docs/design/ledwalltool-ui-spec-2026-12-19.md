# UI spec: make StageBay look and feel like LED Wall Tool (2026-12-19)

Status: PROPOSED. Written from ledwalltool v1.3.1 (MIT, © 2026 Sam Anderson), read from the cloned repo `docs/getting-started.md`, `docs/images/app-data.png`, `app-resources.png`, `app-export.png` and the file names under `LEDWallTool/Views`. Nothing was run (it is a macOS Swift app). No Swift code is reused; this is a layout and flow reference only. The licence notice and credit stay in the README.

Ownership: the build thread owns the app shell (`shell.rs`, `workspace*.rs`). This spec changes nothing there. Staging below says who edits what.

## What LED Wall Tool's window is
One window, four zones, native macOS dark look:

| Zone | Content | Behaviour |
|---|---|---|
| **Sidebar (left, about 250 px)** | Project name and "Not saved" state at the top, then **Project Settings**, then grouped lists: **Walls**, **Processors**, **Media Servers**, **Panel Types**. Each group has a small "+" and each row shows a name and a short size/usage figure on the right (`20×9`, `6/20`). | Click selects and fills the inspector. Right-click gives row actions. Hide/show button at the top. |
| **Workspace tabs (top centre)** | A segmented control: **2D Map**, **Processor Map**, **Comp & Mask**, **Resources**. | One workspace at a time. |
| **Canvas (centre)** | A toolbar of dropdowns and segmented buttons (wall picker, Data / Power / Processors / Structure, Auto / Custom, zoom), a second line of options (Pattern, Start, Max per run, one-line summary), then the drawing. Coloured runs on a dark grid with labelled badges. | The toolbar is per workspace. A legend of runs sits at the bottom of the canvas. |
| **Inspector (right, about 290 px)** | Grouped rows of label and value (`Name`, `Columns`, `Rows`, steppers, dropdowns, switches), then a **Summary** block of computed totals. | Shows the selected sidebar item. Hide/show button at the top right. |
| **Status bar (bottom)** | Totals across the project (panels, pixels, weight, power, circuits, data runs) and, at the right end, a green "No errors" or an error/warning count. | Hover lists issues, click opens the full list. |
| **Top right toolbar** | An "add" menu, print, export and an inspector toggle. | Export opens a sheet: a settings list on the left (switches per sheet type, layout, paper), a live paper preview on the right, then **Done / Print / Export PDF**. |

Other patterns worth copying: **Resources** is a dashboard of capacity bars per processor (green, amber when near the limit) with a **Checks** list at the top that is either "everything is connected" or one fix-it line per failure; the project has a **Project Settings** page in the inspector, not a modal; a **What's New** window after updates; keyboard shortcuts for every main action.

## What maps onto StageBay today
| LED Wall Tool | StageBay today | Gap |
|---|---|---|
| Sidebar with grouped lists and counts | Left **rail** of 52 px icons (Dashboard, Projects, Drawings, Takeoff, Library, Reports, Validation, Settings) plus a project card | Rail is icon-only navigation, not a list of project objects. |
| Workspace tabs in the title area | `Section` enum switches the whole page | No tab bar inside a section. |
| Canvas with a per-workspace toolbar | Drawings canvas with a tool bar (Select, Pan, Route) | Close. Needs the dropdown/segmented styling. |
| Right inspector with grouped rows and a Summary block | Right context panel (320 px) | Same role. Needs the label/value row style and a Summary block. |
| Status bar with project totals and issue count | Status bar with X, Y, units, zoom, cables resolved, offline dot | Add totals and an issue count that opens Validation. |
| Resources page: capacity bars plus Checks | Validation section (findings with fixes) | The Checks list exists. Capacity bars have no data yet (come with the LED wall and signal flow modules). |
| Export sheet with live preview | Export panel with buttons and a result line | No preview. Labels PDF would benefit first. |
| Dark native palette | Dark palette `--bg-0 #111820` and Segoe UI | Already dark. Closest change is density and row style, not colour. |
| Language | French labels | Keep French. Do not copy English strings. |

## How I would stage it (each stage = one small PR, UI tests adapted never weakened)
1. **Tokens and rows (low risk, CSS and small view edits):** inspector label/value rows with a Summary block, segmented controls, status bar totals. No layout move.
2. **Sidebar of project objects:** replace the icon rail by a collapsible left sidebar that lists the project's drawings, cable families and later walls and processors, with counts and a "+" per group. Keep the old rail as the collapsed state so shortcuts and `data-testid`s stay.
3. **Workspace tabs:** a segmented tab bar at the top of the content (Drawings, Takeoff, Library, Reports, Validation) replacing most rail items; Settings moves to the sidebar's Project Settings row.
4. **Export sheet with preview:** the labels PDF first (sheet, copies, start slot on the left, page preview on the right).
5. **Resources:** capacity bars once the signal flow or LED wall modules supply data. Not before; no invented numbers.

## Decisions for Mubeen
- Is "just like" the **layout and flow** (above), or also **macOS styling** (traffic lights, SF font)? StageBay is Windows first, so I propose layout and flow only.
- Keep French labels (proposed).
- Stage 2 and 3 move the navigation. They need the build thread's agreement, since it owns the shell.

## Rules kept
No Swift code or image assets from ledwalltool are copied into StageBay. The UI never computes a length. Existing `data-testid` values keep their meaning.
