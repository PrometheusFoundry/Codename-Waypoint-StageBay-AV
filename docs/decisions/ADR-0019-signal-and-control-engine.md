# ADR-0019: Signal and Control Engine (NDI, audio, lighting)

- Status: PROPOSED. Slice 1 (NDI discovery and routes map, pure core) built.
- Date: 2026-12-27. Direction from the owner's NDI/audio/lighting brief.

## Context
StageBay plans the system (gear, patch, signal flow, LED wall) and has
partial show control (Cues, Media Server, Art-Net/sACN output in `showctl`,
GDTF/MVR import, Audio page with console link, ADR-0018 Live Operations).
It has no live picture of network sources. The brief asks for NDI as part of
video **and** audio workflows, lighting via DMX/Art-Net/sACN (NDI is not a
lighting protocol), and one place that knows which source feeds which
destination.

## Already on main (do not duplicate)
Art-Net and sACN senders and packets (`showctl::dmx`, `app-core::dmxout`),
fixture patch and universe map (`showctl::patch`), GDTF and MVR import,
lighting plan page, cue kinds, Audio page and console link over IP,
`signalflow` (cable links), `ipplan` (networks). Missing: any network source
discovery, any source-to-destination map, Dante/AES67, NDI transport,
Art-Net/sACN *input* and node discovery.

## Decision
1. New pure crate `signalnet` is the model: **sources** (what the network
   announced), **destinations** (from the project), **routes** (intent), and
   **findings** (intent versus what was seen). No I/O, no clock, no SDK.
2. Protocols stay separate adapters behind that model: NDI, Dante, AES67,
   ASIO/WASAPI, Art-Net/sACN. None is called an NDI feature.
3. Honest states: a source is "announced", never "connected" or "live", until
   a transport proves it. Missing sources stay missing; nothing is invented.
4. NDI **discovery** uses the public mDNS service `_ndi._tcp` read by our own
   code (slice 1). NDI **transport** needs the NDI SDK library: loaded
   dynamically at run time only, never committed, never statically linked.
   See `THIRD-PARTY-NOTICES.md` for the conditions.
5. Network switches are OFF at every start, local IPv4 only (as the console
   link already does).

## Licence check (NDI SDK versus MIT)
VERIFIED from docs.ndi.video: the SDK is royalty-free under its own
agreement; headers may go in open-source projects under MIT; binaries may be
redistributed if the app meets the stated terms (ndi.video link where NDI is
chosen, trademark line, DLLs in the app folder, third-party licence file, no
NDI Tools redistribution). That fits MIT for StageBay's own code. UNVERIFIED:
the full SDK agreement text inside the SDK download, and the separate
Advanced SDK terms. No SDK file is committed. Decision on shipping the DLL is
the owner's, later.

## Phases
1. NDI discovery and routes map (pure core) **built**; next: send the mDNS
   query on the LAN (host command, switch OFF at start), Sources page,
   persistence (migration after the Live Ops ones), destinations from gear.
2. Resolution/fps/audio facts per source (needs transport or manual entry).
3. NDI receive for preview and multiview (SDK, dynamic load). **Preview of
   one source built** (slice 4): the runtime installed on the computer is
   loaded at run time, inside a helper process (the same program started with
   `--ndi-preview`) so a library or declaration fault cannot end the show.
   C layouts UNVERIFIED; never run against real NDI. Multiview not built.
4. Audio: NDI audio, channel map, Dante/AES67 as separate adapters.
5. Lighting: Art-Net/sACN input, node discovery, universe monitor, backup.
6. Cross-department rules: LED wall, projector throw, camera-safe zones.
7. Live Operations panel shows state; cues can switch routes.

### Slice 6: output plan (built, pure)
`signalnet::output::plan_outputs` says, per destination, whether its routed
source may be sent to a computer monitor (`Ready`) or why not (no route, not a
screen kind, source not announced, no monitor assigned, monitor missing,
monitor already used). It opens no window. The full-rate output is the next
slice: a second helper process (`--ndi-output`) with its own borderless
window on the assigned monitor, fed by the NDI receiver at source rate, so a
fault there cannot end the show. The preview path (480 px, 5 images a second)
is not used for output. Monitor assignments will be saved with the routes.
NOT RUN: no real monitor, no real NDI.

### Slice 7: sound channel map (built, pure)
`signalnet::audiomap::AudioMap`: named outputs, each fed by one source channel
(1-based) with a gain (-60 to +12 dB) and a mute. `check` reports channels the
source lacks, channel 0, gain out of range, empty or duplicate names; nothing
is clamped silently. `output_levels` turns the receiver's per-channel peaks
into what each output would show. It changes no sample and opens no audio
device; the audio output adapters (NDI out, WASAPI, ASIO, Dante) stay later,
separate slices. Saving and a page come next. NOT RUN: real NDI sound.

### Slice 8: screen output path (decision, first piece built)
Decision (coordinator call, changeable): draw an NDI picture full screen with
a **separate helper process** (`--ndi-output`) that owns one borderless window
on the assigned monitor, not the web windows of the player (frames would go
through the web layer and stutter above 720p30). The window libraries are
`tao` (Apache-2.0) and `softbuffer` (MIT OR Apache-2.0); both are already in
the lockfile through Tauri, so no new package enters the tree, but each becomes
a direct dependency of the helper when it is wired (offline, CPU drawing,
maintenance follows Tauri). Built now: `signalnet::present` (`fit` keeps the
picture's shape with black bars; `blit_bgra` copies a frame into a window
buffer, honours the line stride, refuses short data). Not built: the receiver
loop at full rate, the window, the helper start/stop from the route state.
NOT RUN: any real window, real NDI, Windows.

## Not decided
Where routes are saved (own table vs show-file kind), migration number
(coordinate with slides and lower-thirds threads), SDK shipping.
