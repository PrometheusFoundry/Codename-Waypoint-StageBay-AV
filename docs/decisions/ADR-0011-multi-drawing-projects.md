# ADR-0011: Several drawings per project (and what the Plans tabs can show)

- Status: PROPOSED, AWAITING USER APPROVAL. No code changes with this ADR.
- Date: 2026-12-20. Author: Claude (thread "Add menu keyboard navigation and drawing tabs"); no other agent invoked.
- Context: the Resolve-style UI wants drawing tabs in the Plans workspace (open several drawings, switch, close). Today a project holds exactly one drawing:
  - `workspace` is a single row with one `drawing_source_id` (migration 5); `ProjectWorkspace` has one `plan: Option<PlanSession>`, one `drawing_name`, one `drawing_source_id`.
  - Opening another DXF replaces the plan and retraces every saved route on it with the same picks, with a notice asking the operator to check lengths (`workspace.rs`, "nouveau plan ...").
  - `traced_routes` and `shared_runs` keep snap-id picks and no drawing reference, so a pick cannot say which drawing it belongs to.
  - Already per drawing: the scale / calibration (`drawing_scales`, keyed by `source_id`, with append-only history, ADR-0004).
  - "Close plan" inside a project is today the same as closing the project in the toolbar.
  A tab strip over this model could not switch or close anything honestly, so it is not built.
- Decision (proposed):
  1. **A route belongs to exactly one drawing.** Add `drawing_source_id` to `traced_routes` and `shared_runs`. Route ids stay project-wide (`C-nnn`, high-water mark unchanged), so the cable list, takeoff, pull-sheet links and exports remain one list, with a new "Drawing" column.
  2. **A project has an ordered list of drawings** (`workspace_drawings`: `source_id`, `position`). The old `workspace.drawing_source_id` is migrated to the first row and kept as "last active". Migration is additive; existing projects open unchanged with one drawing and one tab.
  3. **One live plan session at a time.** The active drawing is parsed and traced; others are parsed on switch (cached in memory, never persisted as geometry). Lengths still come only from the engine, per route, on its own drawing's scale. No sum or length is ever computed across drawings in the UI.
  4. **Scale is mandatory per drawing, unchanged.** A route on a drawing with unknown scale stays unresolved, exactly as today.
  5. **A cable cannot span two drawings.** Its length would need a typed, sourced link segment between drawings; until the operator specifies such a rule it stays out of scope and unresolved (never filled in).
  6. **Commands.** `open_drawing` (adds a drawing, makes it active, never touches other drawings' routes), `activate_drawing`, `remove_drawing` (refused while the drawing has routes or runs; never deletes traced routes), and `replace_drawing` (today's behaviour, explicit, with the retrace notice). Closing a tab only hides it (display preference, like layouts); removing a drawing is a separate confirmed action.
  7. **Undo, archive and backup** keep working: the new tables are in the same SQLite file, so backups and the archive carry them.
- Staging (each a small draft PR, tests first):
  - A. Store migration + core model, UI unchanged (single tab behaviour identical; golden tests that an old project reopens with the same lengths).
  - B. DTO and commands (`open/activate/remove drawing`), cable list "Drawing" column, takeoff filter per drawing.
  - C. Tab strip in the Plans workspace (switch, hide, "+" opens the DXF field), saved with the layout preference; keyboard: Ctrl+Tab style cycling uses the keymap, not new fixed keys.
- Rules kept: offline, deterministic, original files preserved with SHA-256, no length invented, imports staged and diffed.
- Risks and open questions for the user:
  - Is "one cable, one drawing" acceptable for the venues in use (a cable that runs across two floor plans)? If not, a typed inter-drawing segment (riser, conduit) needs its own ADR.
  - Drawings with different units in one project: allowed (scale is per drawing), but the takeoff must show each route's drawing so the mix is visible.
  - Memory cost of several large DWG/DXF parses: only the active plan is kept live; large drawings already raise a notice.
- Alternatives rejected: (a) a cosmetic tab strip over the single drawing (no switching; misleading); (b) one project per drawing (splits the cable list, pull-sheet links and exports).
- Not demonstrated: everything above. No fixture with two drawings exists yet; stage A would add a synthetic pair.
- Implementation note (2026-12-22), point 3: the cables of closed drawings count in totals, exports, the pull list, reconciliation and validation. When a drawing closes, its traced routes stay in memory (not its geometry) and the engine recalculates them with the project's current library, inventory and slack. On opening a project, each closed drawing that owns cables is read once, one at a time; files of 30 MB or more wait for the operator or for the next export. Nothing new is saved. A drawing that cannot be read leaves its cables unresolved with the reason. With several drawings the CSV, XLSX and PDF end with a `Plan` column.
