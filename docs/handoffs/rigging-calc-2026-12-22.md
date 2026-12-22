# Handoff: rigging, projector and camera calculations (slice R, part 1)

- Owner: GIDEON thread "Build rigging, projector and LED calculations" (Sonnet 5.5; no named specialist agent invoked)
- Date: 2026-12-22
- Branch: `claude/project-thread-6b1w4a`, based on main 85fc0ea

## Scope
New pure crate `crates/rigging` (`cablepath-rigging`), no drawing surface, no persistence, no migration used yet (42 to 45 stay reserved).
- `projector`: throw ratio to image width and distance, 16:9/16:10/4:3 heights, fit check, lens shift check (vertical up/down, horizontal, per-direction permille limits). Combined V+H "diamond" limit is not modelled and is flagged.
- `camera`: coverage at a distance for wide and tight focal lengths, minimum distance for a subject width. No angle (would need floating point).
- `load`: chain-hoist reactions for one hung group. One hoist, two hoists (lever rule, uplift flagged), three or more refused as `NeedsEngineer` unless the reviewer states an equal-share assumption. Reviewer-supplied factor (no default), utilisation against the hoist WLL, truss self-weight helper. Every result carries method, engine version and the EN/FR notice.

## Decisions
- Integer units only: micrometres, grams, thousandths. Reactions round up.
- Missing weight, rating or lens field stays unresolved; nothing is filled in.
- Notice wording is PROPOSED, not approved (matrix row A31 needs approved wording).

## Checks
- VERIFIED (Linux): `cargo test -p cablepath-rigging` (13 golden tests, hand-derived), also with `--features serde`; clippy `-D warnings`; fmt.
- NOT RUN: workspace-wide tests, Windows, macOS, UI wiring (none yet).

## Remaining
- Persistence (migration 42+) and app-core adapter, a Rigging/Optics page (UI thread reskins later), equipment-library lens data with source refs.
- Slice E (LED additions A22 to A26, migrations 46, 47): not started; the matrix assigns it to a separate slice and the ledwall crate already covers part of it.
- Truss span/UDL checks need manufacturer tables entered as data.

## Next step
Mubeen approves the notice wording; then add the app-core adapter and a save format.
