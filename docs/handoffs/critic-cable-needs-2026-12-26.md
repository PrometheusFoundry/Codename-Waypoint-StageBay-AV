# Handoff: review of the cable needs (ADR-0015)

- **Owner:** CRITIC (read-only subagent). It cannot write files, so GIDEON recorded this from its reports.
- **Date:** 2026-12-26
- **Scope:** `crates/needs`, `app-core/workspace/needs.rs`, the CSV export and ADR-0015.
- **Method:** reading only. CRITIC ran nothing. GIDEON turned the findings into tests, saw them fail, then fixed them.

## Round 1: 15 findings (1 critical, 7 high)

| # | Finding | Now |
|---|---|---|
| F1 | A shared cable number merged unrelated cables | Fixed: ends are compared, `NUMBER_ENDS_DIFFER` |
| F2 | A patch and its signal flow link counted as two | Fixed: two views of one design |
| F3 | DMX 5-pin listed as audio XLR | Fixed |
| F4 | "HD-SDI", "Cat" and library names made their own category | Fixed |
| F5 | An unmeasured trace lost its ends without a word | Said: `TRACE_NOT_MEASURED` |
| F6 | Sheet-only and trace-only cables were never compared | Said: `POSSIBLE_DOUBLE` |
| F7 | An untraced cable took the first linked route, not the longest | Fixed |
| F8 | A length was borrowed through a name two devices share | Fixed: `AMBIGUOUS_NAME` |
| F9 | A count disagreement and a quantity of 0 raised nothing | Fixed |
| F10 | LED wall cables also in the design were counted twice in silence | Said |
| F11 | "1,000" read as 1 ft | Fixed: `SHEET_LENGTH_UNREADABLE` |
| F12 | LED pieces in lengths that are not in stock | Fixed |
| F13 | Commands and parser missing | Added |
| F14 | Duplicate cable ids | Fixed |
| F15 | Summary CSV mixed levels | Split in blocks |

## Round 2: nothing critical, 1 high, 5 medium

- H1: patches and signal flow were one source for the doubts. Fixed.
- M1: a number that names a cable between other ends still joins it. Kept, and said by `NUMBER_ENDS_DIFFER`.
- M2: a link with other ends could take the number first. Fixed.
- M3: "XLR 5pin" was still audio. Fixed.
- M4: `QUANTITY_ZERO` could say the opposite of what happened. Fixed.
- M5: a comment in the CSV export claimed too much. Corrected.

## Round 3: nothing critical, 1 high, 1 medium

- An unknown signal word ("Timecode") joined an SDI cable in silence. Fixed: `TYPE_CONFLICT`.
- The same words under other device names raised nothing. Fixed: `POSSIBLE_DOUBLE`.

## Round 4

Nothing critical or high left. One low note: names that differ only in case
raised noise. GIDEON found it was more than noise: "Triax" and "TRIAX" made two
cables of one. Fixed, with a test.

## Next step

None for CRITIC.
