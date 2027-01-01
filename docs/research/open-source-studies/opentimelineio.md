# Study: OpenTimelineIO (timeline interchange)

Date: 2027-01-01. Status: PROPOSED, docs only. Purpose: ideas for StageBay. **No code was copied or read into StageBay.**
Licence (read from the project's licence file on GitHub, 2027-01-01, not legal advice): Apache-2.0 (LICENSE.txt). **Reuse verdict: ideas only. A reader/writer would need a dependency note first (purpose, licence, offline behaviour, maintenance).**
Verification: only the public README and licence file were read. Nothing was built or run. Statements marked [NYV] come from general knowledge and are Not Yet Verified. Project doc sites were not reachable from the cloud environment.

## What it is
An interchange format and API for editorial cut information: order and length of cuts plus references to external media. Not a media container. C++ core with a dependency-less time library (`opentime`), Python binding, adapter plugins for legacy formats. Described as mature and stable (README [DOC]).

## Ideas for StageBay
- Time as rational values (value plus rate), not floats. Fits our need for exact timecode and frame maths (show-control plan slice 4).
- Time ranges (start plus duration) as the basic unit for cues and media clips.
- Media referenced by id or path, never embedded. Matches our "related media" as refs.
- Markers and free metadata on any item: a model for cue notes.
- Adapters as the only place that knows foreign formats. Same rule as our adapter boundary.
- Possible later: export a show's cue list as an interchange file for edit suites. Not planned.

## Will NOT copy
Code, schema names.

## Fit with cue fields
related media, timing, operator notes.

## Open [NYV]
Schema details and version compatibility.
