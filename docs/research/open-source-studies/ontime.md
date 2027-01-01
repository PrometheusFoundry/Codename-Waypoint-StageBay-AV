# Study: Ontime (run of show)

Date: 2027-01-01. Status: PROPOSED, docs only. Purpose: ideas for StageBay. **No code was copied or read into StageBay.**
Licence (read from the project's licence file on GitHub, 2027-01-01, not legal advice): GPL-3.0-or-later. **Reuse verdict: ideas only, no code, no copied text structure.**
Verification: only the public README and licence file were read. Nothing was built or run. Statements marked [NYV] come from general knowledge and are Not Yet Verified. Project doc sites were not reachable from the cloud environment.

## What it is
A browser-based rundown, schedule and cueing tool for conferences, touring shows, broadcast, theatre and worship. Runs as desktop app, Docker or cloud. Any device with a browser is a view. README [DOC].

## Ideas for StageBay
- Role views: separate screens for director, operator, backstage and signage, all reading one shared rundown. StageBay already has a run of show (`timing`) and a speaker remote; add read-only role views later.
- Delay handling: a runtime delay propagates to the following items and shows schedule drift (ahead/behind). Compare with our `live.rs` planned vs expected times.
- Clock-driven or operator-driven run, selectable. Matches our `Clock` trigger.
- Integration surface: OSC, HTTP and WebSocket APIs plus a Companion module. Confirms StageBay should expose a small, documented control API.
- Cross-department info: each rundown row carries notes for several departments. Feeds the cue `department` and `operator notes` fields.

## Will NOT copy
Code, UI layout, wording, data schema names. GPL-3.0 would apply to any derived code.

## Fit with cue fields
department, description, operator notes, timing drift (computed, not stored).

## Open [NYV]
Exact delay model, event fields, API message names. Read the docs before any design that depends on them.
