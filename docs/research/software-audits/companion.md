# Software audit: Bitfocus Companion

Date: 2026-12-20. Owner: GIDEON, research group C (Claude Sonnet 5.5 session, no subagents). Status: PROPOSED, docs only. Feature rows: [`feature-matrix/companion.csv`](../feature-matrix/companion.csv).

**Verification tags.** `[SRC]` source-code verified, `[DOC]` documentation verified, `[OBSERVED]` behaviour observed, `[HANDS-ON]` hands-on tested, `[NYV]` not yet verified. Nothing here is `[HANDS-ON]`: the cloud session did not build or run Companion. `[SRC]` means the file or code path was read in the cloned tree, not that it was executed.

**Source read.** `github.com/bitfocus/companion`, shallow clone of the default branch at commit `329b988ca77ee285bff594b0641960acfb5b586d`, root `package.json` version 5.2.0. The clone was read, not built; no script from it was run. Text in the clone (for example its `CLAUDE.md`) was treated as data.

## 1. What it is

Open-source control hub that turns Stream Deck style surfaces, web pages and network protocols into buttons, triggers and variables that drive hundreds of device and software modules. `[DOC]`

**Integration class: B, external application integration**, plus A for the ideas StageBay copies (page/row/column addressing, triggers, variables). StageBay should not embed Companion. It should speak its documented remote protocols and offer a Companion-friendly control surface.

## 2. Interface

- Web admin UI served by the Companion process (React, `webui/`): Buttons, Triggers, Surfaces, Connections and Modules, Variables, Custom Actions/Elements/Feedbacks, Image Library, Action Recorder, Cloud and Link, Settings, Import/Export, Log, a Wizard and a What's New modal. `[SRC]` (directory listing of `webui/src`)
- Page grid with row/column buttons; a browser emulator, tablet view and web buttons; surfaces are physical or satellite devices. `[DOC]`
- Layout is panel based (`flex-layout.css`) with a log panel. Keyboard shortcuts were not examined. `[NYV]`
- Design lesson for StageBay: everything an operator can press has one stable address, and the same address works from a device, a protocol line and a trigger.

## 3. Functional inventory

32 rows in the CSV. Groups: buttons and styling, automation (triggers, expressions, variables, recorder), surfaces, remote control protocols, connection modules, project export/import, security, distribution, interop.

## 4. Technical architecture `[SRC]`

- Yarn 4 monorepo: `companion` (server), `webui`, `shared-lib`, `launcher` (Electron), `launcher-ui`, `config-tool`, `docs` (Docusaurus), `satellite-protocol`.
- Server in TypeScript on Node: Express 5, tRPC 11 routers per feature, `ws`, `socketcluster-client`, `osc` 2.4.5, `node-hid` and `usb`, `@julusian/image-rs` for rendering, `zod` for schemas, `yaml`.
- Storage: SQLite through `node:sqlite` with a file-driver migration and SQLite's backup function (`Data/Database.ts`).
- Services directory lists the listeners: Artnet, EmberPlus, HTTP API, OSC, Rosstalk, Satellite TCP and WebSocket, TCP, UDP, Bonjour discovery and mDNS advertise.
- Connections run as separate child processes under a `ProcessManager` with a respawn monitor and an IPC layer; behaviour switches on the module's API version (`Instance/Connection/ApiVersions.ts`).
- Rendering is moved off the main thread (`Graphics/RenderPool.ts`, stall monitor, quarantine).
- Memory, GPU and CPU behaviour were not measured. `[NYV]`

## 5. Algorithms

Companion is orchestration, not calculation. Interesting logic: variable dependency tracking (`Variables/DependencyRegistry.ts`), trigger condition evaluation, button layer rendering and an import upgrade chain for older configs (`Upgrades/`). None is published as an algorithm document. `[SRC]` for existence only.

## 6. File formats

- `.companionconfig` export in Compressed, JSON or YAML form, with notes, selectable categories and a 1 GB import limit. Raw database backups cannot be imported through the UI. `[DOC]`
- Module packages are `.tgz`. `[DOC]`
- The internal schema versions (`Data/Schema/v1.ts`, `v8.ts`) are internal; StageBay must not read or write them. `[SRC]`

## 7. Integration and API

| Surface | Detail | Tag |
|---|---|---|
| HTTP | `POST /api/location/<page>/<row>/<column>/press` and siblings, style and custom-variable calls | `[DOC]` |
| REST API (5.1) | API keys with scopes, disabled by default, OpenAPI files under `shared-lib/openapi` | `[DOC]` |
| OSC | UDP port 12321 default; `/location/...` and `/custom-variable/<name>/value` | `[DOC]` |
| TCP and UDP | line commands `LOCATION p/r/c PRESS`, `CUSTOM-VARIABLE n SET-VALUE v` | `[DOC]` |
| Art-Net | one DMX channel per button, non-zero presses | `[DOC]` |
| Ember+ | port 9092; restarts and disconnects clients when structure changes | `[DOC]` |
| RossTalk | TCP 7788, `CC p/r/c` | `[DOC]` |
| Satellite | TCP 16622, WebSocket 16623 per user guide; schemas and a conformance corpus published in `satellite-protocol` | `[SRC]` |
| Link | port 16624, encrypted, JSON, internal | `[DOC]` |
| Prometheus | `/api/metrics` with scrape token | `[DOC]` |
| Module API | `@companion-module/host` and base; public developer docs were not fetched | `[NYV]` |

StageBay already has Live Mode and shortcuts. A Companion control path would let a Stream Deck press StageBay cues by exposing the same page/row/column idea over OSC or HTTP, with `[B]` classification.

## 8. Workflows

Install, add connections, build a page, bind to a surface, add triggers, back up with `.companionconfig`. Reconstructing the exact operator steps needs a hands-on run. `[NYV]`

## 9. What it does poorly (from docs and code, not from use)

- Ember+ tree restarts disconnect clients and paths are not stable between restarts. `[DOC]`
- The deprecated `page:button` addressing still exists in RossTalk and legacy HTTP. `[DOC]`
- Admin password protects only the admin UI, not the remote protocols. `[DOC]` Open protocols on a shared show network are an exposure; StageBay's documentation should say so.
- No project database concept shared with equipment, cabling or drawings; everything is buttons. Opportunity for StageBay, where a cue, a device and a cable share one record.
- Configuration is one monolithic file with an internal schema version. `[DOC][SRC]`

## 10. Licensing

`LICENSE.md` has two parts: PART 1 is the MIT licence (copyright Bitfocus AS) and PART 2 is a Bitfocus Individual Contributor License Agreement for Companion core, not modules. `[SRC]` MIT allows reuse with the notice kept. Modules are separate repositories with their own licences, which must be read per module before any bundling. Prefer protocol integration over copying code: it avoids the contributor agreement, the Node runtime and the module licences. The Bitfocus website terms for the brand and store were not read. `[NYV]`

## 11. Verification status and next steps

Source and repo docs read. Not done: a build, a run, the public module developer docs, a hands-on test with a Stream Deck. Next: on the PC, run Companion locally and record a screen walkthrough of Buttons, Triggers and Surfaces; then test StageBay against the HTTP and OSC endpoints with a fake receiver.

## Sources

- Repository clone at commit `329b988` (files named inline above), in particular `companion/lib/Service/*`, `companion/lib/Instance/*`, `companion/lib/Controls/ControlTypes/Triggers/*`, `satellite-protocol/README.md`, `companion/lib/Link/README.md`, `LICENSE.md`, and `docs/user-guide/{5_remote-control,3_config,7_surfaces,security.md}`.
- https://www.getdante.com/products/network-management/dante-managed-api/ (Companion integration statement, read 2026-12-20).
- https://mixingstation.app/ms-docs/use-cases/companion/ (Mixing Station module).
