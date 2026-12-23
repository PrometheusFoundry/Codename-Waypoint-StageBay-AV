# UI reskin: whole-app check

- **Owner:** Claude (UI thread). **Date:** 2026-12-23. **Status:** PARTIALLY VERIFIED (Windows NOT RUN).
- **Scope:** design system step 9. Every page opened in the real window in English, at 1180 px, with the
  standard and the largest text.

## What the check found, and what changed
- **Cues and Live:** the row that adds a cue was hidden while the list was empty, so the first cue could not be
  added. Cause: the "hide an empty table" rule in `style.css` (since PR 242). A table with an entry row now stays.
- **Show desk:** since the Back / Go to / macros line was added (PR 256), Panic fell to a second line at 1600 px,
  and at 1180 px that line covered the switches. Each now has its own place at both widths.
- **Language change:** it rebuilds the app, which reset a running show and left Settings. The show runner now
  belongs to the window (`ShowRunner::of_window`), and the app reopens on Settings.
- **Audio right-click menu:** it still looked for the strips of the earlier page, so it was empty. It now has the
  switches, fader to 0 dB or minimum, pan to centre, and rename.
- **Numbers:** `i18n::decimal` gives a comma in French and a point in English, for weights, ratios, percentages,
  power and backup sizes.
- **French left in English:** label count on Deliver, revision mark in Production. "Début" showed as "Home" (the
  key) in the Live list; it is now "Départ" / "Start".
- **Layout:** gear catalogue rows, the AV OFFICE help mark, the diagram's empty text, the long export button.
- Styles of the earlier Audio page removed.

## Checks
| Check | Result |
|---|---|
| `cargo test -p cablepath-desktop-ui` | VERIFIED, 392 passed, 0 failed |
| Clippy with warnings as errors (`collapsible_if` allowed, older code) | VERIFIED |
| Every page at 1180 px, English, standard and large text: no clipped button, no sideways scroll | VERIFIED, mostly with empty pages; Rigging, Racks, Lighting and Cues with content |
| First cue typed, show running through fr > en > fr | VERIFIED, countdown went on |
| Strip menu: 0 dB, minimum, +48 V, mute, rename | VERIFIED |
| Keyboard focus ring | PARTIALLY VERIFIED: one rule for all controls, seen on the pages driven by keyboard |
| Windows, macOS | NOT RUN |

## Known issues
- The built-in gear models have French names in English too.
- Some messages written by the calculation crates stay in one language (French patch clashes, English methods).

## Storage & Cleanup Report
- Disk space before session: 32 GB free, 29 GB at its lowest. After: 35 GB free.
- Storage recovered: 6 GB (linked test programs and incremental caches in `target/debug`).
- Remaining oversized directories: `target/debug` 18 GB (over the 5 GB flag), in a disposable cloud container.
- Skipped: dependency caches, kept for the next build.
- Recommended: none for the PC, nothing was built there.

**Exact next step:** open every page once in the Windows build.
