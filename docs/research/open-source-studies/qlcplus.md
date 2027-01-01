# Study: QLC+ (lighting control)

Date: 2027-01-01. Status: PROPOSED, docs only. Purpose: ideas for StageBay. **No code was copied or read into StageBay.**
Licence (read from the project's licence file on GitHub, 2027-01-01, not legal advice): Apache-2.0 (COPYING). **Reuse verdict: ideas only for now. Apache-2.0 allows reuse with notices, but a dependency or copied file needs a documented decision first (CLAUDE.md dependency rule).**
Verification: only the public README and licence file were read. Nothing was built or run. Statements marked [NYV] come from general knowledge and are Not Yet Verified. Project doc sites were not reachable from the cloud environment.

## What it is
Open-source lighting control for DMX, Art-Net, sACN, MIDI, OSC, HID and OS2L. Runs on Linux, Windows, macOS, Raspberry Pi. Goal stated as reaching commercial-software level (README [DOC]).

## Ideas for StageBay
- Fixture definitions as data files plus a "virtual console" of operator widgets: supports our custom operator panels idea.
- Functions (scene, chaser, sequence) as named reusable items referenced by buttons and cues. Compare with our light cues and lighting groups.
- Input plugins as separate, swappable units (MIDI, OSC, HID): same adapter idea as the show-control plan.
- Our GDTF import already covers fixture data, so do not add a second fixture format.

## Will NOT copy
Code, .qxf format handling, UI.

## Fit with cue fields
related equipment, dependencies (a cue depends on a scene), trigger (MIDI/OSC input).

## Open [NYV]
File format details, function model. Read docs.qlcplus.org before relying on them.
