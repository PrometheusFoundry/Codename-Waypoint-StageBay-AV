# Handoff: show control servers and cue types, slice S1 (pure `showctl`)

Owner: Claude thread "Build Resolume, Smode and OSC show control". Date: 2026-12-22.
Scope: ADR-0014 slice S, first increment. Pure crate work only: no storage, no network, no screen.

## Files
- `crates/showctl/src/servers/{mod,resolume,smode,sim}.rs` (new). `Cargo.toml` gains `serde`, `serde_json` (already in the workspace, both compile to wasm).
- `crates/showctl/src/cues.rs`: new `CueKind::{Server, GoTo, Countdown}`, `Continue::Link`, engine `jump`, `back`, `fire_macro`/`set_macro`, `notify_ended`, `link_waiting`, `panic_pause`, `stop_all`, `set_wall`, `find_number`, `take_notices`. `Eq` dropped from `Cue`, `CueKind`, `Fired` (an action can carry a float).
- Matrix rows M1 to M5, M10, M12 updated to "Part".

## Decisions
1. A cue keeps the server's own id plus the last label. Lookup is by id and kind, never by name: a rename or move is followed, a deletion is NOT FOUND and starts nothing. Same-name elements are offered (`candidates`), never applied.
2. Art-Net triggers are one channel (ON 255, OFF 0) returned as a DMX order; the app must send it through the one lighting sender (`showctl::wire`), not a second socket.
3. Resolume OFF on a clip clears its layer; OFF on a column disconnects all. OSC-only Resolume uses `osc:clip:L:C`, `osc:column:N`, `osc:layer:N` ids and cannot follow renames.
4. GO TO moves NEXT and restores state; with follow or continue it also starts the target (a loop). Countdown is armed by GO and starts the next cue; a clock countdown needs `set_wall`, otherwise it stops the chain and says so (never guesses a length). Link waits for the known length or `notify_ended`.
5. Jump restores the last action per element (clips, columns, layers, timelines, scenes, parameters, parameter states, triggers) and the lights as they ended, with no fade. Markers and OSC commands are triggers and are not restored.

## Sources
- Resolume REST: `https://resolume.com/docs/restapi/swagger.yaml` read 2026-12-22 (paths for connect by id, layer clear, disconnect-all, composition). Resolume OSC addresses mirror those paths: UNVERIFIED, no page confirming them was readable.
- Smode: the bridge script "Pont Smode" (his own code, bridge v16) and the I MISS CUE user manual for ports, ON/OFF rules, Link, Countdown, macros, GO TO, PANIC, STOP ALL.

## Checks
- `cargo test -p cablepath-showctl`: 75 passed (21 servers, 15 new engine). VERIFIED.
- `cargo clippy --workspace --all-targets --exclude cablepath-desktop-tauri -D warnings`, `cargo fmt --all`, `cargo test -p cablepath-app-dto -p cablepath-app-core`: pass. VERIFIED.
- wasm32 check of `cablepath-desktop-ui`: NOT RUN (target not installed in this container; CI runs it).
- Against real Resolume Arena, Smode, the bridge, Art-Net receivers: NOT RUN. Every order is UNVERIFIED on a real server.

## Assumptions to confirm against the real I MISS CUE (could not be run)
- BACK: the last GO'd cue becomes NEXT again with the state before it restored; GO replays it. It does not replay by itself.
- Smode timeline OFF = pause then reset; parameter ON = play, OFF = pause; scene activation via PATCH. From the bridge source, not from a run.

## Known issues, remaining work
- No storage yet: migrations 38 to 41 are unused. Next: server list and cue payload tables, DTOs, then a network client behind OFF-at-start switches limited to private addresses, then the Cues page (server panel, new cue kinds, GO TO box, BACK, macros) and the printable cue sheet.
- Show clock display and remaining time need `duration_s` from browse copied into the cue (`duration_ms`).

## Exact next step
Slice S2: add migration 38 (servers) and 39 (cue payload column), `ServerRecord`, DTO mapping in `app-dto/src/showcontrol.rs` for the new kinds, with round-trip tests.


---
# Slice S2: storage, DTOs, checks (same owner, same day)

## Files
- `crates/project-store`: migration 29 (rebuilds `cues` to allow kinds `server`, `goto`, `countdown`, cont `link`, and a JSON `payload` column; existing cues copied) and 30 (`show_servers`). `ServerRecord`; `CueListRecord.servers`; save and load in one transaction.
- `crates/app-dto`: `CueDto.payload`, `ServerDto`, `CueListDto.servers`; payload helpers in `showcontrol.rs` (server items, GO TO target, countdown); engine mapping of the new kinds and `link`.
- `crates/app-core/src/showcontrol.rs`: mapping, `run_ms`, problems for new kinds (unreadable payload, empty actions, server that no longer exists, GO TO number not in the list).
- Test fixtures that rebuild an old schema drop `show_servers` too (`changes.rs`, `showfile.rs`, `showfile_departments.rs`).

## Decision: migration numbers 29 and 30, not the reserved 38 and 39
The store runs only migrations above a project's version, and its upgrade tests expect 1 to latest with no gap. A migration that lands later with a lower number would be skipped on projects already past it. Slice S took the next free numbers; the matrix now says so. Other slices must do the same and renumber on rebase.

## Checks
- `cargo test --workspace --exclude cablepath-desktop-tauri` and clippy `-D warnings`: pass (VERIFIED). New tests: servers and kinds round trip with rollback on bad JSON, unknown server kind, duplicate id; upgrade from version 28 keeps old cues; payload round trips.
- wasm32 check of the UI crate: NOT RUN here. No UI change in this slice.

## Next
S3: network client (HTTP and OSC, Art-Net through `showctl::wire`) behind OFF-at-start switches, private addresses only, tested against a local fake server.

---
# Slice S3: network client (same owner, same day)

## Files
- `crates/app-core/src/servernet.rs` (`ServerNet`): per-server on/off set (empty at every start), status light, browse with a 2 s cache, `run` of a server cue's items. Own std-only HTTP/1.1 client (no new dependency; chunked bodies handled), OSC through the existing `OscSender`, Art-Net triggers returned as `DmxOrderDto` for the one lighting sender (not sent here).
- `crates/app-dto`: `ServerStatusDto`, `BrowseElementDto`, `ItemOutcomeDto`, `DmxOrderDto`.
- Tauri commands `server_set_on`, `server_status`, `server_browse`, `server_run`; UI wrappers in `api.rs`. No screen uses them yet.
- `showctl::servers::Element` is serde now (typed-in elements are stored as JSON).

## Rules kept
Off at start and nothing sent to an off server; IPv4 literals on the local network only, no host names, no broadcast; NOT FOUND starts nothing and the server is asked once more before deciding; a renamed or moved element comes back as `followed` for the cue to adopt; a failed action does not stop the others.

## Checks
11 tests against a fake server on this machine (`crates/app-core/tests/servernet.rs`): off at start, rename followed, deleted clip not found, layer clear, 500 is an error, green and red light, Smode bridge list and play, outside addresses refused, Art-Net trigger, simulation, manual OSC over UDP. Workspace clippy `-D warnings`: pass. Real Resolume, Smode, bridge: NOT RUN.

## Known
The backend lock is held during a call (1 to 2.5 s timeout), so a dead server slows the others. Fine for rehearsal; move to async if it bites.

## Next (S4)
Screen: server panel (add, edit, light, browse, drag into cue), server/GO TO/countdown cue types, GO TO box, BACK, macros, printable cue sheet. Waiting for the live-view PR (moves the running show to `show_run.rs`, adds migration 31); my fired-item handling goes in `show_run::fired`. Use migration 32 or later.

---
# Slice S5: printable cue sheet (same owner, same day)
`crates/export/src/cue_sheet.rs`: `cue_sheet_pdf(&CueListDto, &CueSheetMeta)` makes a Letter portrait PDF with the server list, one row per cue (number, name, one-line action, pre-wait, follow mode, empty Notes column to write in), paged, French or English, no clock (date and revision passed in), same input same bytes. 4 tests; clippy clean. Not wired to a button yet: the Cues page button waits for the live view PR (it owns `cue_ui.rs`). Visual check of the PDF in a viewer: NOT RUN.

---
# Slice S4: Cues page screen (2026-12-23, Leptos)

## Files
- `apps/desktop-ui/src/servers_ui.rs` (new): servers panel (add by type, edit name/IP/port/universe with the local-network check, on/off switch, status light, Check, Browse, ON/OFF into a new server cue, remove).
- `show_run.rs`: server cues start through `server_run` when they fire; Art-Net trigger orders go into the lighting state (one sender, HTP); answers kept for the desk; `back`, `go_to`, `fire_macro`, `set_macro`, `set_server_on`. Servers are switched off when another project loads.
- `live_ui.rs` (Desk): Back, GO TO box, macros M1 to M4 (cue picker each), notes for what a server refused or could not find, renamed elements adopted back into the cue.
- `cue_ui.rs`: kinds Go to and Countdown (length `12:30` or time `@20:30`), continue mode Link, target column for all kinds, cue sheet button.
- `server_ui.rs`: `dmx_levels`, `outcome_notes` (3 tests); `cue_ui.rs`: 2 tests.
- `app-core` `Workspace::export_cue_sheet`, Tauri command `ws_export_cue_sheet` (PDF in the project's exports, language of the export language).

## Checks
- `cargo test -p cablepath-desktop-ui --lib` (9) and `--test i18n`: pass. VERIFIED.
- wasm32 `--features tauri` clippy: no warning in the files of this slice (warnings remain in `rigging_ui.rs`, another thread's).
- Tauri crate build: NOT RUN (container lacks gtk libraries). One command added, mirroring `ws_export_gear_patch`.
- app-core build with the new export: NOT RUN separately beyond the UI crate's build; no test for `export_cue_sheet`.
- Real window click-through, real Resolume/Smode/Art-Net, PDF opened in a viewer: NOT RUN.

## Left
- Macro assignments last for the session only.
- Link waits for the known clip length; servers send no end-of-clip message yet.
- A server cue is created per click in the browser; adding to an existing cue and typed-in elements are not wired.
- I MISS CUE show reader: needs a sample show `.json` from Mubeen.
