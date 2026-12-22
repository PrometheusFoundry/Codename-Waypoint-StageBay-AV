# ADR-0012: Flashback runs inside StageBay

- Status: **PROPOSED**, built in slices on Mubeen's instruction of 2026-12-22 ("litterally integrate all the function and ui of flashback ... inside of Stagebay"). Replaces the playback half of ADR-0009 option C.
- Source: `flashback-player` @ `db654a7` (v1.3.0, Mubeen's own private code).

## Decision
StageBay hosts **Flashback's own operator screen and playback engine, unchanged** (`crates/showplayer/web`), and replaces only its Electron main process with Rust (`crates/showplayer`). The Media Server page is Flashback.

| Option | Result |
|---|---|
| Keep the OSC bridge (ADR-0009) | Rejected by Mubeen: two programs |
| Rewrite the UI and engine in Leptos and Rust | Months, and a worse player until it is finished |
| Ship Electron inside StageBay | A second 150 MB Chromium next to WebView2 |
| **Host the page, port the main process** | Every screen and cue type at once. WebView2 is Chromium, as Electron is |

## How it works
- `Host::handle(request) -> reply` is plain Rust with no Tauri in it. The shell serves it at a private address (`http://flashback.localhost/` on Windows). It is not a network port: nothing outside StageBay can reach it.
- `host/bridge.js` offers the `window.sp` object that Electron's `preload.js` offered. Calls are requests; events are one waiting request per page; media is read in parts, up to 4 MB each.
- `host/host.html` holds the operator page and the playback page, joined as Flashback's own split mode joins its two windows.
- `Platform` is the list of things only the shell can do: windows, displays, dialogs, staying awake.
- `flashback-slot.js` keeps one player frame alive for the whole session. Leaving the Media Server page, opening a project or changing language does not stop a cue.
- Nothing starts (no OSC port, no MIDI) until the Media Server page is first opened.

## Safety
- Lighting, network cues and OSC in are the operator's own Flashback settings. A first start copies the installed Flashback's settings (read only) but always starts OSC on this computer only, never on the network.
- The page gets no StageBay or Tauri command. A local file is served as a picture or sound, never as a page.
- A display that a show names but this computer does not have gives a window, not a full screen over the operator.
- Closing StageBay asks to save the show. A page that does not answer within 3 seconds cannot hold StageBay open.
- An older crash-recovery copy is renamed and kept, never overwritten.

## Costs
- About 1.2 MB in the app. New direct dependencies, all already in the tree: `sha2`, `windows-sys` (Windows), `webkit2gtk` (Linux test bench only). No network use at runtime beyond what the operator sets up.
- Updating Flashback means copying its `src/` again. The tests then list any call the host does not know.
- Shows stay `.showplayer` files. Linking them to the project database (ADR-0010) is a later step. Until then, StageBay's own Cues page and Flashback's cue list are separate lists.
- `dragDropEnabled` is off for the main window: Flashback reorders cues by drag and drop, which Tauri's file drop blocks on Windows.
