# StageBay UI/UX recommendations

> Product-design guidance for the current StageBay codebase. This document proposes interaction and information architecture; it does not claim that proposed UI is implemented. Priorities are product-design recommendations, not a delivery commitment.

## Design direction

StageBay should feel like a focused AV engineering workstation: dense enough for technical work, calm enough to scan under pressure, and predictable across modules.

- **Visual language:** charcoal workspace, restrained blue for primary actions, teal for verified/healthy states, amber for review, red only for blocking errors. Avoid turning every panel into a card.
- **Information hierarchy:** project context first, task workspace second, object inspector third. Keep global navigation stable.
- **One source of truth:** never re-calculate engineering values in the view layer. Show units, source, revision and status beside important values.
- **Progressive disclosure:** expose the next useful decision; keep advanced configuration in an inspector or expandable section.
- **Review before apply:** imports, bulk edits, inventory changes and external outputs need preview, clear impact and explicit confirmation.
- **Explainability:** every calculated number should answer “where did this come from?” with a source route, rule, setting or input.
- **Operator safety:** destructive and live actions are distinct, labelled, keyboard-safe and reversible where possible.
- **Consistency:** shared patterns for empty states, errors, loading, dirty state, save status, tables, filters, inspectors and keyboard shortcuts.
- **Accessibility:** visible focus, keyboard operation, text labels in addition to colour, adequate contrast and scalable text.

## Recommended application shell

1. **Top bar:** project name and status, active drawing, units, save state, undo/redo where supported, global search/command palette and help.
2. **Left navigation:** stable module list grouped by Plan, Engineer, Prepare and Operate. Keep current module highlighted; show only meaningful status counts.
3. **Central workspace:** one dominant work surface. Avoid stacking many equal-weight panels.
4. **Right inspector:** context-sensitive object details and actions. It should collapse and remember width.
5. **Bottom status rail:** current tool, selection count, coordinate/measurement context, background operation status and local/connected state.
6. **Global command palette:** searchable actions and navigation, with shortcut hints and recent actions.

## Module-by-module recommendations

### 1. Project workspace and lifecycle

**Primary task:** understand project health and move quickly into the next engineering task.

- Use a project landing page with a compact event header: client/event, venue, dates, project owner, active drawing and last saved time.
- Put four or five high-signal indicators across the top: unresolved routes, open validation errors, inventory shortfall, unreviewed imports and upcoming show milestones.
- Below, use a two-column layout: recent activity / next actions on the left; “needs attention” queue on the right.
- Make every finding actionable: clicking it opens the exact object and module, not just a generic settings page.
- Add a clear project lifecycle menu: New, Open, Save, Save As/Copy, Backup, Restore, Archive. Use confirmation and a destination summary for restore.
- Show save state as Saved / Saving / Unsaved changes / Save failed. Never imply a save succeeded before the backend confirms it.

**Avoid:** a dashboard made only of decorative KPI cards; metrics without drill-down; hiding important project warnings below the fold.

**Priority:** P0. This is the orientation layer for every other module.

### 2. Drawing and CAD workspace

**Primary task:** inspect source geometry confidently and understand what the viewer did or did not interpret.

- Make the drawing canvas the dominant surface (roughly 70–80% of available width on a desktop).
- Keep a compact vertical tool rail for Select, Pan, Measure, Calibrate, Route and Annotate. Show active tool and shortcut.
- Put layer visibility, entity details and source-file diagnostics in a collapsible right inspector.
- Add a persistent drawing context strip: filename, units, scale/calibration state, active layer and drawing revision.
- Provide Fit drawing, Fit selection, Zoom to route, Reset view and layer search.
- When entities are skipped or a drawing is truncated, show a visible diagnostic with counts and affected entity types. Link to a “what is not rendered” details view.
- Make layer controls keyboard accessible and provide isolate / show all / hide all actions.
- Use a non-blocking calibration preview showing picked points, drawing distance, entered real-world distance and resulting scale before applying it.
- For multi-drawing projects, use tabs with clear active state, dirty marker and close confirmation.

**Avoid:** treating an imported drawing as a plain image; silently assuming units; hiding unsupported geometry in a log.

**Priority:** P0. Drawing trust is foundational to measured takeoff.

### 3. Cable Path and measured route creation

**Primary task:** trace a physical path and produce a defensible cable requirement.

- Keep the plan visible while a route is created. Route geometry should be high contrast; unrelated geometry should dim slightly, not disappear.
- Use a route inspector with ordered waypoints, source/destination, cable family, measured length, allowance policy, calculated requirement and resolution state.
- Show live geometry feedback while tracing, but clearly distinguish preview values from committed core calculations.
- Support insert waypoint, remove waypoint, reorder where meaningful, undo last pick, close route, reverse direction and duplicate route.
- Make snapping mode and snap target visible. Provide a temporary snap override for dense drawings.
- Use a route list/dock with filters for unresolved, selected, cable family, drawing and destination.
- Selecting a route in the list should zoom to it; selecting it on the canvas should highlight its row.
- Add route-level provenance: drawing name/revision, measured geometry, unit settings, slack policy and any manual adjustment.
- Distinguish “not yet assigned”, “needs review”, “resolved” and “excluded” rather than using one generic warning state.

**Avoid:** putting all route fields in a long form; ambiguous length labels; silently adding slack or rounding in the UI.

**Priority:** P0. This is StageBay's signature workflow.

### 4. Takeoff summary and grouping

**Primary task:** understand totals, group requirements and find incomplete routes.

- Present a compact summary ribbon with route count, resolved count, unresolved count and total required length. Label totals as resolved-only when applicable.
- Default to a grouped table by cable family and standard length, with expandable route contributors.
- Add filters for drawing, department, destination, route status and cable family.
- Make every total clickable to reveal its contributing routes and calculation sources.
- Keep unresolved routes in a dedicated queue; never silently fold them into resolved totals.
- Add a clear distinction between measured length, policy allowance and final required length.
- Support CSV/PDF export only from the current reviewed state, with a preview of row count and included filters.

**Avoid:** donut charts as the only status explanation; totals without units; mixing unresolved routes into totals.

**Priority:** P0.

### 5. Pull-sheet import and source reconciliation

**Primary task:** import a source list without losing the original meaning or accidentally applying bad mappings.

- Use a staged import wizard: Select file → Detect columns → Map fields → Preview rows → Resolve exceptions → Apply.
- Keep original source text and normalized values side by side. Preserve source row number and source filename.
- Show a mapping confidence/status per row: Matched, Ambiguous, Unmatched, Excluded. Do not auto-apply ambiguous matches.
- Offer batch mapping for repeated product names, with a preview of affected rows.
- Allow the operator to exclude a row with a required reason and an audit note.
- Show duplicate detection and quantity/unit parsing warnings before apply.
- Keep import revision and applied timestamp visible; allow comparison with the previous import.
- After apply, show a concise impact report: created/updated mappings, unresolved rows and changes to takeoff.

**Avoid:** a modal with a giant spreadsheet and a single Import button; hiding excluded rows; treating a fuzzy match as a confirmed match.

**Priority:** P0.

### 6. Cable library

**Primary task:** maintain consistent cable definitions that routes can reuse.

- Make the library a searchable table with columns for name, family, connector, construction, standard lengths, slack policy, active/archive state and usage count.
- Use a right-side edit inspector rather than a full-screen form.
- Support duplicate-as-new, archive/unarchive and bulk import/export with preview.
- Flag duplicate or near-duplicate definitions before saving.
- Show where a cable type is used in the current project before editing or archiving it.
- Keep inventory family matching explicit; show when a library type shadows an inventory family name.
- Separate global reusable templates from project-specific definitions if/when both scopes exist.

**Avoid:** deleting types that existing routes depend on; using display names as hidden identifiers.

**Priority:** P1.

### 7. Inventory and stock review

**Primary task:** apply a stock snapshot and understand what is available versus required.

- Keep import staged: Preview → Review → Apply. The preview must clearly state that nothing is applied yet.
- Show inventory revision, source filename, import time and any parsing warnings.
- Group stock by cable family and length. Separate owned quantity from total cable length; never imply a piece count is a length.
- Compare required, available and shortfall in one aligned table with a compact horizontal bar.
- Add “show contributing routes” and “show source stock rows” drill-downs.
- Make stale inventory revisions visible when the library or pull list has changed.
- Preserve rows outside the current inventory and explain why they are outside it.

**Avoid:** a green “covered” state when the inventory revision is stale; silently merging unlike cable families.

**Priority:** P0.

### 8. Validation and findings

**Primary task:** resolve important problems in the right order and record intentional exceptions.

- Use a severity-sorted issue queue: Errors, Warnings, Information. Within each severity, preserve logical/source order.
- Each finding should include a plain-language title, why it matters, affected object, source context, recommended next step and a direct “Open object” action.
- Add filters by module, severity, object type, status and accepted/dispositioned state.
- Show open counts separately from accepted warnings. Acceptance must never look identical to a fix.
- Require a reason or note for accepted warnings when the decision could affect delivery.
- Keep a history of changes/dispositions, including who/when if identity support is added.
- Add “validate again” and show which checks changed since the previous run.

**Avoid:** red-only visual cues; issue lists with no route back to the source object; treating accepted warnings as resolved fixes.

**Priority:** P0.

### 9. Reports, exports and delivery

**Primary task:** create a predictable, reviewable handoff package.

- Organise outputs by purpose: Warehouse, Cabling, Engineering, Show, Department and Archive.
- Use an export centre with format, destination, included data, filters, revision and generated timestamp.
- Show a preview before writing files. For multi-file exports, list every file and its purpose.
- Add a “delivery readiness” checklist sourced from validation and unresolved items.
- Keep export errors attached to the failed file, with Retry and Open destination actions.
- Include project identity, units, revision and generation timestamp in every supported report.
- Offer repeatable export presets, but always show the active preset and its filters.

**Avoid:** one generic Export button with unclear output; exporting hidden or unresolved rows without telling the operator.

**Priority:** P1.

### 10. Cable labels

**Primary task:** print the right labels on the right stock without wasting a sheet.

- Keep settings beside a live page preview: label stock, copies, first available slot, orientation and margins.
- Show occupied and unused label positions clearly.
- Add a print-safe preview at actual dimensions and a calibration test page.
- Warn when the content overflows a label or the selected stock cannot fit the required quantity.
- Keep QR/barcode content human-readable as a fallback.
- Remember recent label presets per project, while showing the currently selected stock.

**Avoid:** a preview that scales away physical dimensions; ambiguous “copies” versus “number of labels”.

**Priority:** P1.

### 11. Signal Flow

**Primary task:** understand device connectivity and catch invalid or over-limit links.

- Offer two synchronized views: a node-and-link canvas for topology and a table for precise editing/review.
- Group devices by room, rack, stage position or subsystem. Keep grouping editable and visible.
- Give every device a stable ID, display name, device type and location.
- Each link should show source port, destination port, signal type, cable and length/limit state.
- Put manufacturer-specified limits beside the field where the operator enters them; do not invent defaults.
- Highlight disconnected ports, duplicate IDs, cycles where relevant and links beyond the entered limit.
- Clicking a link should reveal the exact validation rule and the entered source for its limit.
- Provide a print/export view that remains readable in monochrome.

**Avoid:** a spaghetti diagram with no grouping; hidden link direction; built-in limits that are not grounded in user-entered documentation.

**Priority:** P1.

### 12. Video and LED-wall planning

**Primary task:** configure walls, processors, data, power, cables, labels and parts while understanding constraints.

- Use a wall-first canvas with a scaled panel grid and clear dimensions, pixel resolution and panel type.
- Provide tabs for Wall, Processor, Data, Power, Cables, Labels and Parts, matching the existing domain structure.
- Keep a persistent system summary: wall count, total pixels, processor assignment, port utilization, power circuits and unresolved findings.
- Make port and circuit allocation visible on the wall map; use a legend and avoid relying on colour alone.
- Add a “why this is flagged” explanation for each planner finding.
- Support saved presets and duplicate wall configurations, but show exactly which values are inherited.
- Add a parts list that can be traced back to each wall/processor configuration.
- Include a clear boundary between calculated recommendations and operator-confirmed deployment.

**Avoid:** hiding port/circuit overloads in a report tab; a visually impressive wall diagram with no underlying values.

**Priority:** P1.

### 13. Audio and console foundations

**Primary task:** edit a console model safely and understand whether the UI is offline or actually connected.

- Keep connection state prominent: Offline / Connecting / Connected / Reconnecting / Error. Current local-only editing must be unmistakably labelled offline.
- Use a channel-strip layout with consistent fader, mute, pan, channel name, meter placeholder and selection states.
- Add bank navigation and a compact channel overview for fast movement across large consoles.
- Keep console model and address configuration in a connection inspector, separate from strip editing.
- Before network control is introduced, add a deliberate arm/connect step, visible target device and a safe disconnect control.
- Make keyboard focus safe around faders; provide numeric entry and accessible slider labels.

**Avoid:** controls that look live when they only modify local state; sending network commands on field changes without an explicit connection state.

**Priority:** P2 until the console bridge is implemented.

### 14. Network planning

**Primary task:** document network infrastructure and identify addressing or topology conflicts.

- Use a topology canvas plus a structured device/IP table.
- Model VLAN, subnet, gateway, switch, port, device and link as explicit fields.
- Provide an IP plan view with duplicate-address and out-of-subnet warnings.
- Group by network purpose (control, media, lighting, audio, guest) without assuming a universal VLAN scheme.
- Keep credentials and secrets out of plain project notes and exported diagrams.
- Make network assumptions explicit and mark unverified links as planned, not confirmed.
- Provide a printable patch/port schedule.

**Avoid:** silently assigning addresses; presenting an intended topology as tested connectivity.

**Priority:** P2; keep the workspace clearly labelled as planning until implementation is verified.

### 15. Media-server planning

**Primary task:** connect media-server outputs, playback surfaces and signal destinations to the production plan.

- Start with a clear system overview: server, outputs, GPUs, display surfaces, processors and signal destinations.
- Use a patch matrix to map server outputs to processors/surfaces.
- Track resolution, refresh rate, colour format and connector constraints as explicit operator-entered specifications.
- Provide a compatibility review before confirming a route.
- Link each output to Signal Flow and Video/LED objects rather than duplicating device records.
- Mark unsupported or unverified hardware capabilities as unknown, not compatible by default.

**Avoid:** inventing model capabilities; presenting the concept workspace as a functioning media-server control system.

**Priority:** P2.

### 16. Documentation and production records

**Primary task:** keep technical decisions, source documents and revisions findable.

- Use a document register with type, revision, owner, date, related module/object and status.
- Support tags and full-text search across filenames and extracted metadata where available.
- Attach documents to the relevant drawing, device, route, wall or cue.
- Keep an activity timeline for important engineering decisions and accepted exceptions.
- Make the source of each imported value traceable to a file and row/page when possible.
- Include a clean project handoff index with relative paths and generated timestamps.

**Avoid:** an unstructured file dump; duplicating documents without showing which revision is current.

**Priority:** P2.

### 17. Run of Show and cue scheduling

**Primary task:** build a dependable sequence with clear start/end times and durations.

- Use a table-first cue list with cue number, name, duration, calculated start, calculated end and notes.
- Provide drag-to-reorder with explicit keyboard alternatives and stable cue identity.
- Show the schedule start time and time-zone/local-clock assumption prominently.
- Make marker/hold/wait cues visually distinct from timed cues.
- Add schedule warnings for invalid durations, overlaps or gaps where the timing model supports them.
- Include a compact timeline view as a companion to the table, not a replacement.
- Provide print and export views that include the calculated times and revision.

**Avoid:** editing calculated start/end times as if they were independent inputs; ambiguous time formats.

**Priority:** P1.

### 18. Live mode

**Primary task:** operate the show with minimal cognitive load and no accidental navigation.

- Use a dedicated full-screen mode with only current cue, next cue, remaining time, local clock and essential status.
- Make current and next states unmistakable through text and layout, not just colour.
- Use very large type and strong contrast. Keep secondary details subdued.
- Add a configurable “operator safe area” with only the controls needed during a show.
- Require deliberate confirmation for high-impact actions such as stop, reset or panic.
- Show clock unavailable / schedule invalid states explicitly; never display a guessed countdown.
- Provide a clear exit-live action that does not alter the schedule.
- Support keyboard operation with protected shortcuts and a visible shortcut reference.

**Avoid:** dense dashboards, hidden time assumptions, tiny controls or destructive actions near GO.

**Priority:** P1 for the live view; higher before any external show-control output.

### 19. Show Control / cue list

**Primary task:** prepare and run cue logic while keeping output state observable and safe.

- Separate cue editing from cue execution. Use a clear Edit / Standby / Running state.
- In edit mode, provide cue number, type, trigger, armed state, fade/delay and target details.
- In standby, show the next armed cue and the expected action summary.
- Make GO, Standby, Stop and Panic physically distinct, consistently positioned and keyboard-safe.
- Display output status per protocol/universe/device; distinguish simulated/local state from transmitted state.
- Add a preflight checklist before network output is armed.
- Record cue fired, skipped, refused and panic events in a timestamped event log.
- Provide a rehearsal/simulation mode that cannot accidentally transmit.

**Avoid:** controls that look connected while no packets are sent; making Panic a normal-sized neighbour of other buttons.

**Priority:** P1 for safe editing and simulation; P0 safety gate before any real-world output.

### 20. Production / departments / change inbox

**Primary task:** coordinate technical departments around shared project information and explicit acknowledgement.

- Use a Master overview with department status, open changes and report readiness.
- Give each department a focused workspace showing only its owned objects and changes.
- Use a change inbox with before/after summary, affected departments, impact note and acknowledgement state.
- Distinguish “seen”, “acknowledged”, “no impact” and “resolved”; acknowledgement is not the same as completion.
- Provide filters by department, change type, urgency and age.
- Make permissions visible and explain refusals in plain language.
- Add a project activity log for decisions and handoffs.

**Avoid:** assuming a notification means the department has accepted the change; hiding cross-department impact.

**Priority:** P1.

## Cross-module interaction standards

| Pattern | Recommendation |
|---|---|
| Search | Global command/search for navigation and actions; local filters for table content. |
| Tables | Sticky headers, column resize, sensible defaults, saved filters, keyboard row navigation and clear empty states. |
| Inspectors | Context-aware right panel; preserve selection when switching tabs; provide “open in module”. |
| Status | Text + icon + colour; distinguish unknown, pending, warning, error, accepted and verified. |
| Imports | Preview first, show row-level exceptions, apply explicitly, report the impact. |
| Destructive actions | Confirm with object name and consequence; provide undo or backup path when possible. |
| Units | Always show unit labels; respect project unit settings; never silently mix imperial and metric. |
| Save state | Persistent save indicator; distinguish local edits from persisted project state. |
| Keyboard | Consistent shortcuts, visible focus, command palette and no shortcuts that hijack text entry. |
| Errors | Explain what failed, what remains safe, and the next recovery action. |
| Localization | English/French labels should not clip; test long French strings and plural forms. |
| Empty states | Explain why the module is empty and give one direct next action. |

## Suggested implementation sequence

1. **P0 — trust and navigation:** shell consistency, project overview, drawing context, route inspector, import review, takeoff drill-down and validation queue.
2. **P1 — production readiness:** library/inventory comparison, reports, labels, signal-flow visualisation, LED planner hierarchy, run-of-show table and Live mode.
3. **P2 — expansion:** audio connection states, network planning, media-server planning, documentation register and deeper production coordination.
4. **Safety gate:** do not expose real network/control output as operational until connection state, preflight, output monitoring, panic/stop behaviour and event logging are verified.

## Design acceptance checklist

- Can a new operator identify the active project, drawing, units and save state in under five seconds?
- Can every calculated total be traced to contributing routes and rules?
- Can every warning take the operator directly to the affected object?
- Can an import be fully reviewed before it changes project state?
- Can an operator tell local simulation from a live external connection at a glance?
- Can the primary workflows be completed without a mouse?
- Are French and English layouts both readable at common desktop window sizes?
- Does every module explain its empty, loading, error and unavailable states?
