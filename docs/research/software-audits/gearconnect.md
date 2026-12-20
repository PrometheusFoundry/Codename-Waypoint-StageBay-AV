# GearConnect: software audit

Date: 2026-12-20. Owner: GIDEON (assembly thread). Status: PROPOSED. Role in StageBay: AV system-engineering reference for the **System Designer** (spec 21.1). Feature rows: `../feature-matrix/gearconnect.csv`.

Evidence: **Documentation verified** from two public pages (home and pricing at gearconnect.ca, read 2026-12-20). **Hands-on tested: none.** No account was created, nothing was scraped, no data or library content was copied. Proprietary product: reference only.

## A. Interface (from the public feature list)

- Drag gear from a library onto a canvas, connect ports. Compatible ports light up when a connection starts [1].
- Connections route themselves around gear, collapse into tags when gear is moved apart (click a tag to jump to the other end), and a tag can show the far gear, gear plus port, or port only [1].
- CAD-style selection: full and crossing selection, then a subtype filter in a selection toolbar [1].
- Item Settings edits any mix of selected items together; ports order themselves logically and can be reordered; unused ports can be hidden and the layout recalculates [1].
- Layers (named, coloured, show or hide), labelled auto-sizing groups, drawing pages and sheets, formatted text notes, title block editor, cable legends, printing, a "draft" appearance for a classic CAD look [1][2].
- Not verified: keyboard shortcuts, context menus, multi-monitor, dock behaviour (not on the pages read).

## B. Functional workflow reconstruction (from the page order)

1. New drawing, pick gear from the library (or make custom gear, Pro).
2. Place gear, add expansion cards with their ports.
3. Connect ports (validated in real time); bulk-patch same-group ports in one click.
4. Add IP address, notes, manufacturer to any gear.
5. Group, layer, page; edit the title block.
6. Generate reports; export PDF, JPG, and on higher tiers PNG, SVG, CSV, Excel [2].
Failure behaviour (what happens on an invalid connection beyond "validation") is **Not yet verified**.

## C. Technical architecture

Not stated on the pages read. Whether it is a web app, a desktop app or both is **Not yet verified**. An earlier StageBay note (`docs/design/integration-plan-2026-12-19.md`) calls it a web tool; that was not re-checked. Teams tier and "automatic version history up to 100" [2] imply hosted storage.

## D. Algorithms

Observable only: port-group matching for bulk patch, orthogonal auto-routing, port-compatibility validation. Exact rules are not public. StageBay must write and test its own independently: compatibility as data (signal type, connector, direction) in the project database, as `crates/signalflow` already treats limits ("data supplied by the caller", never invented).

## E. File formats

"Import GearConnect files" is listed [2]. The format was not read and will not be reverse engineered. No import is promised. Interop, if any, uses the user's own exports (CSV, Excel, PDF) from tiers that offer them.

## F. Licensing and limits

Tiers: free Starter (no project or size limit, one drawing page, PDF and JPG, CSV export of reports), Pro, Teams (invite members) [2]. Terms of service not read. Public pages only, per Mubeen's instruction; no library data is copied; StageBay builds its own equipment catalogue.

## G. What it does poorly for StageBay's goals (PROPOSED analysis)

- Drawings are not tied to a measured floor plan, so cable length is outside the tool; StageBay joins signal flow to the takeoff in one database.
- Collaboration is hosted; the spec requires offline, local-first operation.
- Library content is theirs; StageBay's catalogue must be user-owned and importable (GDTF, see `vectorworks.md`).

## H. Integration assessment

None to the product. **Native** System Designer. Interchange through open files only (CSV, GDTF/MVR where relevant).

## I. Evidence ledger and gaps

All rows come from [1] and [2]. Gaps: help centre or documentation pages (no public URL was found; a guessed docs host was not allowed on the network and was not pursued), terms of service, file format. Next step: Mubeen can paste GearConnect export samples of his own, which would allow File Format Compatibility work.

## Sources

1. GearConnect home page, https://www.gearconnect.ca/.
2. GearConnect pricing page, https://gearconnect.ca/pricing.
