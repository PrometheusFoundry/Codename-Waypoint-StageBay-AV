# UI reskin: Lighting page

- **Owner:** Claude (UI thread). **Date:** 2026-12-23. **Status:** PARTIALLY VERIFIED (Windows NOT RUN).
- **Scope:** design system step 5c. No change to the patch rules in `crates/showctl`.

## What changed
- `lighting_ui.rs`: each universe is drawn as 16 lines of 32 channels with one named block per fixture.
  A clash is a red block that names both fixtures, and red is used for nothing else.
- The panel on the right saves each field when it changes; the "Apply" button is gone. A refused value goes
  back to the saved one and says why.
- `lighting_plot.rs`: the plot takes the position from one surface instead of up to 40 000 cells. Positions and
  the group shift accept feet and inches or metres. Half a position is refused, never completed.
- `lighting_mvr.rs`: the MVR review takes the middle of the page while it waits for an answer.
- Right-click: "remove from the plot" replaces "Apply"; `docs/ui/context-menus.md` follows.

## Decisions
- Positions stay stored in whole millimetres. A value typed in feet and inches is rounded to the nearest one.
- The Cues page is not part of this work: it is being rebuilt with the single cue screen.

## Checks
| Check | Result |
|---|---|
| `cargo test -p cablepath-desktop-ui` | VERIFIED, 391 passed, 0 failed |
| Clippy with warnings as errors (`collapsible_if` allowed, older code) | VERIFIED |
| Real Linux window at 1600 px: clash shown then cleared, refused address, half position, placing by typing and by click, group shift, tab kept | VERIFIED |
| Real Linux window at 1180 px in English | VERIFIED |
| MVR review | PARTIALLY VERIFIED: render tests only, file picker not driven |
| Windows, macOS | NOT RUN |

## Known issues and remaining work
- Whole-app pass: English, 1180 px, large text, keyboard, Windows.

## Storage & Cleanup Report
- Disk space before session: 32 GB free. After: 32 GB free (cloud container allowance).
- Storage recovered: 0. Build artifacts removed: none.
- Remaining oversized directories: `target/debug` 22 GB (over the 5 GB flag), in a disposable cloud container.
- Skipped: cleaning `target`, because the whole-app pass is built from it next.
- Recommended: none for the PC, nothing was built there.

**Exact next step:** go through every page in English, at 1180 px and with the large text.
