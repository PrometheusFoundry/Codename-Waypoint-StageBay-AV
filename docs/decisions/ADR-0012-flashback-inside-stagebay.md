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
- The operator page (`http://flashback.localhost/`) and the playback page (`http://flashback-engine.localhost/`) have different addresses, so WebView2 is expected to give each its own process, as Flashback's split mode did. `flashback-slot.js` joins them. A hung or crashed operator screen leaves the running cue alone.
- VST3 plug-ins run in Flashback's own helper program (`vst.rs`), as before. Their sound goes over a WebSocket on 127.0.0.1 (`link.rs`), changed on 2026-12-23: the private address passes StageBay's window thread, which made gaps. The link takes only the playback page, with a random key; if it does not open, the sound goes over the private address as before.
- Light cues may name the fixtures of the open StageBay project (`host/light-patch.js` around the unchanged `patch.js`). The show's own patch goes first, so an old show lights the same lamps; a name that differs between the two gives a warning in the patch window and the pre-show check.
- All lighting leaves through one place, `showctl::wire`: one socket, one sACN source, one count per universe. When a light cue and the Cues page drive the same universe, the highest level wins per channel, and a part that is silent for 2.5 s lets go.
- `Platform` is the list of things only the shell can do: windows, displays, dialogs, staying awake.
- `flashback-slot.js` keeps one player frame alive for the whole session. Leaving the Media Server page, opening a project or changing language does not stop a cue.
- Nothing starts (no OSC port, no MIDI) until the Media Server page is first opened.

## Safety
- Lighting, network cues and OSC in are the operator's own Flashback settings. A first start copies the installed Flashback's settings (read only) but always starts OSC on this computer only, never on the network.
- The page gets no StageBay or Tauri command. A local file is served as a picture or sound, never as a page.
- A display that a show names but this computer does not have gives a window, not a full screen over the operator.
- Ctrl+Shift+F12 puts black over every output from any program; again to remove. The primary display and StageBay's own are never covered. If playback crashes, the same covers hide the desktop until the outputs are back. After more than 3 crashes in a minute nothing is reloaded and the covers stay until the key is pressed.
- Closing StageBay asks to save the show. A page that does not answer within 3 seconds cannot hold StageBay open.
- An older crash-recovery copy is renamed and kept, never overwritten.

## Costs
- About 1.2 MB in the app. New direct dependencies, all already in the tree: `sha2`, `windows-sys` (Windows), `webkit2gtk` (Linux test bench only). One new one: `tauri-plugin-global-shortcut` (`docs/third-party`). No network use at runtime beyond what the operator sets up.
- Updating Flashback means copying its `src/` again. The tests then list any call the host does not know.
- Shows are `.stagebay-media` files (Mubeen, 2026-12-22). The content is still Flashback's format, so a show goes back to Flashback by renaming it. What the operator reads says StageBay: `web.rs` changes those words as it serves the pages, the files stay Flashback's. OSC addresses keep `/showplayer` and `/flashback`, because Companion setups use them.
- Linking show files to the project database (ADR-0010) is a later step. Until then, StageBay's own Cues page and Flashback's cue list are separate lists.
- `dragDropEnabled` is off for the main window: Flashback reorders cues by drag and drop, which Tauri's file drop blocks on Windows.
