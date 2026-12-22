# companion (Bitfocus Companion)

Owner: GIDEON audit thread. Date: 2026-12-22. Status: PROPOSED. Docs only.
Upstream: `bitfocus/companion`, audited at `edc6545` (2026-12-21), version 5.2.0, Node >= 26.15. Read-only shallow clone; nothing run.
Depth: structural survey plus reading the HTTP API docs, route list, satellite protocol README. Earlier audit: `docs/research/software-audits/companion.md`. Labels: **VERIFIED** / **UNVERIFIED**.

## 1. What it is
A TypeScript application that turns control surfaces (Stream Deck and others) and network triggers into button actions over hundreds of device modules.
- Services in `companion/lib/Service/`: `HttpApi`, `RestApi/` (OpenAPI served at `/openapi.json`, Swagger UI at `/docs`, token auth), `OscApi`, `TcpUdpApi`, `Artnet`, `EmberPlus`, `Rosstalk`, `Satellite*` (TCP and WebSocket), `MdnsAdvertise`. **VERIFIED**
- HTTP control (documented): `POST /api/location/<page>/<row>/<column>/press|down|up|rotate-left|rotate-right|step`, `style` changes (bgcolor, color, text), and custom variable set. Legacy `/press/bank/...` routes also exist in `HttpApi.ts`. **VERIFIED**
- REST API v2 (5.1+) for configuration, with schema in `shared-lib/openapi`. **VERIFIED**
- `satellite-protocol/` is a separate package (zod schemas, line codec, JSON schemas, a conformance corpus `satellite-protocol-corpus.json`) so other implementations can check agreement. **VERIFIED**

## 2. Licence
MIT for the application, plus a Bitfocus contributor licence agreement for the core (`LICENSE.md` Part 1 and Part 2). **VERIFIED**. Modules are separate repositories with their own licences (**UNVERIFIED**; the file says third-party licences are collected from builds). StageBay would not contribute to the core, so the CLA does not bind it.

## 3. Useful functionality
| Item | Use in StageBay | Department |
|---|---|---|
| HTTP `press` and `style` endpoints | StageBay cues trigger Companion buttons; Companion buttons trigger StageBay GO | Playback / Show Control |
| OSC and TCP/UDP triggers | Same, for hosts without HTTP | Playback / Show Control |
| Satellite protocol (a surface client over TCP/WebSocket) | A StageBay "surface" could appear as a Companion satellite, giving buttons and feedback without a Stream Deck driver. Conformance corpus makes a Rust client testable | Playback / Show Control |
| Module ecosystem (devices from Resolume to mixers to PTZ cameras) | Reach devices StageBay will never implement | all departments (control only) |
| OpenAPI generation pattern | StageBay's own local control API could publish the same way | Technical Documentation |

## 4. Decision
- **External application, connected over documented HTTP and OSC.** No Companion code copied. Highest return of the twelve for the effort, and it is already Phase 6 of the roadmap.
- **Native piece:** a `crates/integration` Companion target (HTTP client, OSC out) and, second, a satellite client behind a feature flag (MIT permits porting the codec; the corpus is the test).
- Rejected: embedding Node or Companion modules in the installer (size, Node 26 requirement, update duty).

## 5. Maintenance, security
Very active, large community. Companion's HTTP API has no auth by default on legacy routes (tokens exist for REST v2): StageBay must bind to local addresses by default and send credentials only to targets the user lists. Treat Companion responses as untrusted data.

## 6. Priority
P1 (control). Preserve: Show Control switches stay OFF at start; failed sends are shown, not swallowed.
