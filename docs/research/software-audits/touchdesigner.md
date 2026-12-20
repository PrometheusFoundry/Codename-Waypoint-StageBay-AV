# Software audit: TouchDesigner

Date: 2026-12-20. Owner: GIDEON, research group C (Claude Sonnet 5.5 session, no subagents). Status: PROPOSED, docs only. Feature rows: [`feature-matrix/touchdesigner.csv`](../feature-matrix/touchdesigner.csv).

**Verification tags.** `[SRC]` source-code verified, `[DOC]` documentation verified, `[OBSERVED]` behaviour observed, `[HANDS-ON]` hands-on tested, `[NYV]` not yet verified. TouchDesigner is closed source, so there is no `[SRC]` here, and nothing is `[HANDS-ON]`.

**Sources read 2026-12-20** from `docs.derivative.ca` (the vendor wiki): Operator Family, .toe, .tox, Palette, Python, Perform Mode, Window COMP, Web Server DAT, Touch In CHOP, NDI In TOP, Syphon Spout In TOP, Art-Net, OSC In CHOP, MIDI In CHOP, Timecode, Network Protocols, TouchEngine, Licensing. The main site `derivative.ca` refused automated fetches (403, from the site itself) and is `BLOCKED`; no pricing page other than the wiki's Licensing table was read.

## 1. What it is

A node-based real-time visual programming environment for generative and interactive media, installations and live visuals, by Derivative. `[DOC]`

**Integration class: B, external application integration**, plus A only for small generic ideas. The master spec says not to recreate TouchDesigner. StageBay's job is to document a TouchDesigner machine in a system (inputs, outputs, network addresses, licence) and to talk to it over OSC, MIDI, Web Server or Art-Net, and to exchange `.tox` components as opaque files.

## 2. Interface `[DOC]`

- Network editor of operators connected by wires; operators cook when inputs change. Seven operator families. Component operators contain nested networks, giving paths.
- Palette of reusable components.
- Designer Mode for editing and Perform Mode for running, toggled with F1 and Esc; Perform Mode renders only one Window COMP (the default is `/perform`).
- Layout, parameter dialog, shortcuts and the Pane system were seen in the glossary only. `[NYV]` for behaviour.
- Lesson for StageBay: a strict separation between an editing view and a run view, with one key to switch, matches the Live Mode work already in the repo.

## 3. Functional inventory

23 rows. Groups: network model, project files, scripting, performance, network and media I/O, timing, integration, output, licensing.

## 4. Technical architecture

Closed source. Documented: real-time GPU cook engine, a bundled Python, POCO 1.13.3 inside the Web Server DAT, GPU shared memory for Spout and Syphon, Spout requiring an NVIDIA or AMD GPU on Windows. `[DOC]` Languages, rendering back-ends and threading are `[NYV]`.

## 5. Algorithms

Not published. The network protocol note describes behaviour only (reliable vs unreliable, streaming vs messaging, unicast vs multicast). Time-sliced CHOP transport in Touch In is described qualitatively. `[DOC]` No calculation here should be copied; build independently validated implementations where needed.

## 6. File formats

- `.toe` project file and `.tox` component file. `[DOC]` Contents: networks, operators, parameters, pane layouts and optional MIDI settings; media external unless embedded.
- `toeexpand` and `toecollapse` convert to and from an ASCII form. `[DOC]` These are vendor tools; StageBay must not parse or write `.toe` or `.tox` itself.
- Private `.toe` and `.tox` (editing blocked) exist on Pro. `[DOC]`

## 7. Integration and API

| Path | Detail | Tag |
|---|---|---|
| OSC | OSC In CHOP and DAT, UDP, port must be free, many senders | `[DOC]` |
| MIDI | MIDI In CHOP with a full event list | `[DOC]` |
| HTTP and WebSocket | Web Server DAT, optional TLS, Basic authentication only through Python, POCO 1.13.3 | `[DOC]` |
| Art-Net and DMX | DMX In/Out CHOPs, Art-Net DAT | `[DOC]` |
| NDI | NDI In TOP, metadata as XML | `[DOC]` |
| Spout and Syphon | same machine only | `[DOC]` |
| Touch In and Out | TCP link between two TouchDesigner processes | `[DOC]` |
| TouchEngine | host `.tox` in other apps, Unreal plugin, SDK on GitHub, licence section on page | `[DOC]` (SDK not read) |
| Timecode | SMPTE with drop-frame | `[DOC]` |

OSC Out CHOP and the full parameter lists were not read. `[NYV]`

## 8. Workflows (not hands-on)

Build a network, wire controls to OSC or MIDI, save `.toe`, run in Perform Mode on the show machine. The reconstructed show-day flow for StageBay is: create a TouchDesigner device record, choose its inputs, record its OSC address map as documentation, send cue OSC from the cue list. `[DOC]`

## 9. What it does poorly (docs-based opinions, marked)

- Security is the user's problem: Basic authentication only through custom Python, per the Web Server DAT page. `[DOC]`
- Many protocols need separate vendor tools (NDI runtime, Spout driver limits). `[DOC]`
- Free tier is capped (1280x1280) and cannot be used for paid work; a company must buy Commercial or Pro. `[DOC]`
- Projects are binary blobs without a stable external API for diffing; only the ASCII tools help. `[DOC]`

## 10. Licensing

Table read from the vendor Licensing page. Non-Commercial is free, for personal, educational or evaluation use, not for paid work, resolution limited to 1280x1280. Educational is for students and institutions. Commercial and Pro may be used in paying projects; Pro adds support, private files, Sync In/Out, hardware frame-lock, projector calibration and RenderStream. Prices shown on the page at the time of reading were 300, 600 and 2200 USD for Educational, Commercial and Pro; they will change. `[DOC]`

A technical director paid to run a show needs a Commercial or Pro key. StageBay ships no Derivative code and no TouchDesigner assets, and tests must run without TouchDesigner installed.

## 11. Verification status and next steps

Documentation only. Next: on a PC with a Non-Commercial key (evaluation use only, not for client work), build a tiny OSC receiver network, record its address map, and test a StageBay OSC sender against it. Read the OSC Out, Web Client and Perform Mode startup pages.

## Sources

`docs.derivative.ca/` pages named at the top, fetched 2026-12-20.
