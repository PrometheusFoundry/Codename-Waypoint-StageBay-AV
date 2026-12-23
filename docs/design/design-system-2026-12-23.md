# StageBay design system and reskin plan

- Owner: Claude (UI)
- Date: 2026-12-23
- Status: shared styles built; page-by-page reskin PROPOSED, starts when the module pages are merged

Goal, in the user's words: "a new reskin into the entire UI so it matches everything."
This is based on a tour of every page in the real window, with fonts, heights and colours read from the page itself.

## The look
A tool for people who run shows: dense, dark, flat, quiet. The show desk (Cues and Live) is the reference for the rest.
The one loud thing on a page is the value that matters there: the countdown on the desk, the length in Cable Path, the level in Audio. Everything around it stays quiet.

## Rules
| Part | Rule |
|---|---|
| Surfaces | `--void` between panels, `--bg-0` for work areas and wells, `--bg-1` for panels, `--head` for title strips. No shadows except on things that float |
| Blue | Chosen, or measured. Never decoration |
| Green, amber, red | Runs or resolved, check this, no value or danger. Always with a word |
| Type | Source Sans 3. Menus and tables 13, titles 14, secondary 12, small 11, all scaled by the text-size setting. Two weights: 400, and 600 for titles. No capitals for labels, no monospace |
| Figures | Equal width, right aligned in tables |
| Controls | 24 px high: button, field, list, search. Corners 2 px |
| Panel title | Weight 600, no line. The underline belongs to tabs only |
| Side panels | `--side-l` 220 px and `--side-r` 300 px on every page, 200 and 256 under 1360 px |
| Page | One strip of tabs or a title, then panels down to the bottom bar. No empty band under them |
| New item | Typed in the row under the table, in the table's own columns |
| Primary button | One per page at most |
| Empty page | One line that says what goes here, and the button that starts it |
| Unknown value | Shown as unknown, in red words. Never a zero, never subtle |
| Not built yet | Not shown. No list of things to come |

New pages use `.split` (list and right panel) or `.concept-ws` (left, centre, right) and the shared controls. They do not set their own colours, sizes or widths.

## Done with this change (`style.css` only)
- One field style for every input, list and text box: before, lists were 30 px high beside 24 px fields, and each page had to be added to a long selector.
- Lists, checkboxes, radio buttons and sliders are drawn by StageBay, so they look the same on Windows, macOS and Linux. Checkboxes were white squares on the dark page.
- Audio faders stand upright and follow the pointer. In the Linux window they were lying flat.
- Panel titles and tabs no longer look the same.
- One width for left panels and one for right panels.
- Pages without a bottom strip fill the window (Video and LED, Equipment and patch).
- Hard-coded colours and sizes in the audio strips and drawing dialogs replaced with the shared ones.

## Reskin, page by page
Each step is one small pull request with before and after pictures from the real window.

| Step | Page | What changes | Waits for |
|---|---|---|---|
| 1 | Project | Three rows of buttons and paths become one start panel: recent projects, new, open, and the drawing. Totals move to the right panel | Done |
| 2 | Cable takeoff | The three stacked bars become one bar; actions on a selection show only when something is selected | Done |
| 3 | Equipment and patch | Patch list as a real table with an export button instead of a text box; add row under the table | Done |
| 4 | Video and LED | One start page; the wall, 3D view, composition, canvas and labels are large views; lists and tables on the shared parts | Done |
| 5 | Audio | Rebuilt as a console: mixer and processing views, own file `audio.css` | Done |
| 5b | Rigging and AV OFFICE import | Each projector, camera and hung group is drawn to scale over its figures; what is missing is named. The import is one list to tick | Done |
| 5c | Lighting | A universe is 16 lines of 32 channels with one named block per fixture; plot and MVR import on the shared parts | Done |
| 5d | Cues | Show desk and list repaired at every width. Groups, fades and text cues are separate work | Layout done |
| 6 | Media server | StageBay's surfaces, type and colours over the player's own layout. Same functions, same places. Green stays for GO and running | Done |
| 7 | Network and Documentation | The IP list is the Network page. Racks (drawn front and rear) and the gear list are the Documentation pages. The two pages of things to come are gone | Done |
| 8 | Delivery, Library, Production, Validation, Settings | Small differences: long explanations become help on demand, one table style | Done |
| 9 | Whole app | English texts, 1180 px width, text-size setting, keyboard focus | Done on Linux; Windows check NOT RUN |

## Open point
The media server page is the player's own interface, asked for as is. The plan recolours it and leaves its layout and functions alone.
