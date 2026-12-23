# Handoff: the Media Server page in StageBay's colours

- Owner: Claude
- Date: 2026-12-23
- Follows: `claude-ui-reskin-racks-ip-gearlist-2026-12-23.md`
- Status: PARTIALLY VERIFIED (Linux; Windows and macOS NOT RUN)

## Scope
Colours and type only. Every control stays where it was and does what it did. Blue marks what is chosen, green what runs. Panel titles, buttons and numbers are written as in the rest of StageBay.

## How
- The files in `crates/showplayer/web` are not changed. `src/look.rs` exchanges their colours as they are served, in `styles.css`, `waveform.js` and `cart.js` only: a colour in any other file can be content of a show.
- `host/stagebay.css` comes after the player's own sheet: font, blue accent, filled buttons, sliders.
- Three tests watch an update of the player: a colour of the table that is gone, a dark tone with no StageBay tone, and the order of the two sheets.

## Changed beyond colour
- The name of the cue standing by was cut at the width of the label above it. It now uses the whole column.
- On a Show page narrower than 1420 px the large buttons left no room for that name. They are a little smaller there.
- The cue colour called Blue was drawn green. It is blue now, so a show that uses it looks different in the list. Nothing in the show file or on the outputs changes.

## Checks
| Check | Result |
|---|---|
| Tests of the crate | VERIFIED, 63 passed |
| `scripts/e2e/player-functions.js` | VERIFIED, 32 of 32 functions |
| `scripts/e2e/player-browser.js` (playback, outputs, crashes) | VERIFIED |
| Pictures at 1180, 1400 and 1600 px in Chromium: list, cart, Show page, inspector tabs, settings, menu | VERIFIED |
| Start of the page in the real window on Linux | VERIFIED |
| Windows (WebView2), macOS | NOT RUN |

## Known limits
The page stays in English and its toolbar is still cut at the right on narrow windows, as before.

## Skills
frontend-design and ui-ux-pro-max (its search database is not installed in the cloud session).

## Next step
Lighting and Rigging, then a check of the whole app.
