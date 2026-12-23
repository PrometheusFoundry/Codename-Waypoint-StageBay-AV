# UI reskin: Rigging page and AV OFFICE import

- **Owner:** Claude (UI thread). **Date:** 2026-12-23. **Status:** PARTIALLY VERIFIED (Windows NOT RUN).
- **Scope:** design system step 5b. No change to the calculations in `crates/rigging`.

## What changed
- `rigging_ui.rs` rewritten: three lists on the left, the chosen projector, camera or hung group drawn to
  scale in the middle with its results, and its values on the right. Every value can now be changed after it
  was entered; before, a mistake meant deleting the setup and typing it again.
- `rigging_draw.rs` (new): the drawings. Weights are shown rounded up, never down.
- A setup is added by its name. Whatever is empty is named under "NON RÉSOLU"; nothing is filled in.
- Lengths accept feet and inches or metres. A text that is not a number is refused. Before, an unreadable
  weight silently became "unknown".
- `avoffice_ui.rs`: the review is one list per kind, with a tick for each line. What the file could not give
  stands in its own block. All cables are listed, not the first 50, and racks, networks and walls already in
  the project are counted.
- Right-click menu entries for the Rigging page, and its line in `docs/ui/context-menus.md`.
- `ctx_menu.rs` test: a test id may also be handed to a helper instead of being written on the element.

## Decisions
- The hoist-load notice keeps its text and its "PROPOSÉ" line: the owner has not approved the wording.
- The load factor has no default. The reviewer states it.
- Method lines come from the engine and stay in English.

## Checks
| Check | Result |
|---|---|
| `cargo test -p cablepath-desktop-ui` | VERIFIED, 0 failed |
| Clippy with warnings as errors (`collapsible_if` allowed, older code) | VERIFIED |
| Real Linux window, 1600 and 1180 px: projector, camera, group, refusals, focus after Tab, right-click | VERIFIED |
| Two-hoist figures against a hand calculation (180 kg at 20', 225 kg at 28', hoists at 5' and 35') | VERIFIED: 142.5 and 262.5 kg |
| AV OFFICE review | PARTIALLY VERIFIED: tested and drawn with synthetic data, file picker not driven |
| Windows, macOS | NOT RUN |

## Known issues and remaining work
- Lighting and Cues pages, then the whole-app pass (English, 1180 px, text size, keyboard, Windows).

## Storage & Cleanup Report
- Disk space before session: UNVERIFIED (not measured at the start). After: 32 GB free of the session allowance.
- Storage recovered: 0. Build artifacts removed: none.
- Remaining oversized directories: `target/debug` 22 GB (over the 5 GB flag), in a disposable cloud container.
- Skipped: cleaning `target`, because the next page is built from it in the same session.
- Recommended: none for the PC, nothing was built there.

**Exact next step:** restyle the Lighting page once its current work has landed.
