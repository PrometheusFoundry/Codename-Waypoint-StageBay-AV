# Software audit: Mixing Station

Date: 2026-12-20. Owner: GIDEON, research group C (Claude Sonnet 5.5 session, no subagents). Status: PROPOSED, docs only. Feature rows: [`feature-matrix/mixing-station.csv`](../feature-matrix/mixing-station.csv).

**Verification tags.** `[SRC]` source-code verified, `[DOC]` documentation verified, `[OBSERVED]` behaviour observed, `[HANDS-ON]` hands-on tested, `[NYV]` not yet verified. Nothing in this file is `[HANDS-ON]`: the cloud session has no access to the app or a console. Sources are listed at the end; all were read on 2026-12-20.

## 1. What it is

Mixing Station is a commercial remote-control app for digital mixing consoles, by Mixing Station GmbH. It runs on iOS, Android, Raspberry Pi and Desktop (Windows, macOS, Linux). `[DOC][1]` It is not open source, so no source-code claims are possible.

**Integration class (spec section 23): B, external application integration.** StageBay talks to the desktop app's API and the app talks to the console. StageBay must not draw simulated faders or meters; every level shown comes from the API. `[DOC]`

## 2. Interface (observable from documentation only)

- Start view, then a mixer view with fader layers, a channel strip, a layer editor and a main menu with Show, Auto EQ and Settings. `[DOC][2]`
- Settings split into global app, user and channel-strip settings. Global settings hold REST, OSC, permissions, network and USB MIDI. `[DOC][2]`
- Custom layouts: user-built screens whose elements hold actions in slots (Click, Long Click, Color and so on); an action only offers parameters compatible with the element. `[DOC][2]`
- Desktop: layers can open in a separate window (press and hold the layer button); multi-window behaviour is configurable. `[DOC][2]`
- Sends on faders, DCAs, IDCAs and MCAs reuse the fader layers instead of adding screens. `[DOC][2]`
- Layout screenshots and keyboard shortcuts were not examined. `[NYV]`

## 3. Functional inventory

See the CSV, 29 rows. Highlights:

- Control: faders, EQ, dynamics, sends, DCA family, mute via parameter paths. `[DOC]` (parameter coverage per console not checked `[NYV]`)
- Monitoring: channel meters, gate and compressor gain reduction, RTA, RF levels. `[DOC][3]`
- Scenes: MS Scenes are console-independent snapshots with recall scope and channel remap. `[DOC][2]`
- Tools: Auto EQ, feedback detection, macros, re-gain, batch edit. Only Auto EQ was read in depth. `[DOC]` for Auto EQ, `[NYV]` for the others.

## 4. Technical architecture

Not publicly documented beyond the API. Programming language, engine and file formats are `[NYV]`. The app talks to consoles through vendor protocols; the pages say to follow each manufacturer's network instructions. `[DOC][2]`

## 5. Integration and API

| Surface | Detail | Tag |
|---|---|---|
| REST over HTTP | Desktop only; enabled in global settings; port configurable; self-hosted explorer at `http://localhost:<port>` | `[DOC][3]` |
| WebSocket | JSON envelope `{path, method, body}` in, `{path, method, body, error}` out | `[DOC][3]` |
| Subscriptions | `POST /console/data/subscribe` with a path such as `ch.*.mix.lvl` and format `val` | `[DOC][3]` |
| OSC over UDP | `/con/v/<path>` and `/con/n/<path>`; set with an `f` argument; bundles unsupported; subscribe with `/hi/v` or `/hi/n` at least every 5 s | `[DOC][3]` |
| Metering | `POST /console/metering2/subscribe`; types 0, 1, 10, 11; interval 30 to 1000 ms; max 500 values per subscription; binary is base64 int16 big-endian dB x 100 | `[DOC][3]` |
| Authentication | Off by default; write can be disabled or password protected | `[DOC][3]` |
| App state | Top and bottom state on `/app/state` | `[DOC][3]` |
| Companion | Module needs REST on | `[DOC][4]` |

Endpoint-level contracts are `[NYV]`: the authoritative list is served by the running app. StageBay code must not hard-code endpoints from this file; it must read the live explorer first on a PC with the app.

## 6. Algorithms

- Metering encoding is fully specified in the docs (int16 BE, scale 100). A StageBay decoder is a small, testable function. `[DOC]`
- IDCA fader keeps stored channel ratios and moves all member faders proportionally; the exact maths is not published. `[DOC]` for the behaviour, `[NYV]` for the implementation.
- Auto EQ fits a target curve from a 3 to 5 s pink-noise measurement; the algorithm is not published. `[DOC]`

## 7. File formats

MS Scene files exist and can be recalled across consoles; their structure is not documented in the pages read. `[NYV]` Do not assume any compatibility with StageBay project files.

## 8. Workflows

Connect console, configure channels, adjust routing and processing, manage scenes, monitor audio (spec 26.6). The documented API path for StageBay is: enable REST, open a websocket, read `/app/state`, subscribe to values and meters, write values only when the permission allows. `[DOC]`

## 9. What it does poorly (opportunities for StageBay)

These are observations from the documentation, not from use. `[DOC]` unless marked.

- The API is desktop-only, so a fixed install needs a PC or Pi running the app. `[DOC][3]`
- No authentication by default on a network that other crews share. StageBay should warn when it finds the API open and writable.
- Scenes are app-local files with no stated link to show documents, cue lists or equipment records. StageBay can attach scene IDs to cues.
- Channel labels and patch data live in the console and app, not in a system drawing. StageBay's signal flow can hold the patch of record and compare it with the console. `[NYV]` (depends on what endpoints expose)
- Licence activation is per account and platform (see section 10), which matters when a venue shares laptops.

## 10. Licensing and redistribution

Commercial. One-time purchase unlocks one mixer series on one platform, up to 4 devices of that platform. Subscription unlocks all mixers on any platform, up to 4 devices. Licences are tied to an account. `[DOC][5]` StageBay ships no Mixing Station code or assets. Using the documented API from StageBay requires the user to own a licence for the desktop app. The API terms of use were not found as a separate document `[NYV]`.

## 11. Verification status and next steps

| Claim area | Status |
|---|---|
| API shapes, metering format, licence model | `[DOC]` |
| Endpoint list, auth details, console behaviour | `[NYV]` |
| Anything about running the app | not done (no access in cloud) |

Next: on the PC with the app and any console or its offline demo, enable REST, save the explorer output to `docs/research/` as evidence, and re-tag the endpoint rows. Never send show data to the vendor.

## Sources (read 2026-12-20)

1. https://mixingstation.app/ms-docs/ (home and navigation)
2. https://mixingstation.app/ms-docs/print_page/ (single-page print version of the docs, covers settings, layouts, actions, MIDI, scenes, IDCA, MCA, App-Link, Auto EQ, versions and platforms)
3. https://mixingstation.app/ms-docs/use-cases/apis/
4. https://mixingstation.app/ms-docs/use-cases/companion/
5. https://mixingstation.app/ms-docs/license/overview/

Earlier draft table reused as a cross-check: `/mnt/project-files/research-drafts-2026-12-20/mixing-station.md` (its facts re-verified against the sources above).
