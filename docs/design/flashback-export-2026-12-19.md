# StageBay → Flashback Player export (module 5, first step)

Status: PROPOSED, stage 1 built (`crates/showplayer`). Flashback Player is the user's own private app; it was read only, never changed.

## What Flashback reads
A `.showplayer` file is plain JSON: `{ name, cues: [...], settings?, carts? }`. On open, `normalize` fills every missing cue field from per-type defaults, so a cue only needs `id`, `type`, `number`, `name`, `notes` (source: `src/model.js`, `src/app.js loadShowData`, Flashback 1.3.0).

## What StageBay writes
A show of **memo cues**, one per item, in order: a run-of-show or pull checklist the operator steps through with GO. Memo cues play no media, so nothing can go missing and nothing can reach an output.

Planned inputs (next steps): takeoff rows (cable, from, to, length, type), then the module 4 run of show with timings.

## Not in scope
Writing media, output or VST settings, and OSC. Flashback's own PRs 1 and 2 are a separate stream.

## Open checks
- PARTIALLY VERIFIED: a memo cue passes through Flashback's own `Model.normalize` (run in Node, read-only) and gains all defaults. Opening a file in the real app on the user's PC is NOT RUN.
- Decide the cue number scheme and whether groups map to cable families.
