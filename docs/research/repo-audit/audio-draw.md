# audio-draw

Owner: GIDEON audit thread. Date: 2026-12-22. Status: PROPOSED. Docs only.
Upstream: `ab-audio-tools/audio-draw`, audited at `46387a7` (2025-11-09). Read-only shallow clone (1.1 MB); nothing run.
Depth: the repository is small; the manifest, schema, component list and library files were listed, individual component code was not read in full. Labels: **VERIFIED** / **UNVERIFIED**.

## 1. What it is
A Next.js 14 and React 18 "interactive node-based audio patchbay editor": device nodes with typed ports, cable edges, a palette of devices, connector types, SVG device art, export to image (`dom-to-image-more`) and file, projects stored in SQLite through Prisma. **VERIFIED** (`package.json`, `prisma/schema.prisma`, `components/`).
Files: `CableEditor`, `ConnectionEdge`, `ConnectorIcon`, `DeviceNode`, `DevicesPalette`, `EditorCanvas`, `Toolbar`; `lib/deviceSchema.ts`, `export.ts`, `validation.ts`; 8 sample device SVGs. **VERIFIED**
Data model: `Device` (name, slug, `schemaJson` ports and metadata) and `Project` (JSON nodes, edges, positions). **VERIFIED**

## 2. Licence
README says MIT, but **no LICENSE file exists at the repository root** (the root listing shows none). **VERIFIED** absence. Until the author confirms, treat the code as all rights reserved: ideas only. Ask the owner to add a licence file before any reuse; the README statement alone is not relied on.

## 3. Useful ideas
| Idea | StageBay approach | Department |
|---|---|---|
| Typed ports and connector icons on a node canvas | StageBay `crates/signalflow` already has devices, links and per-signal length limits; the UI idea of a connector-typed patch canvas feeds the Signal-flow designer (roadmap phase 3) | Audio, Signal flow |
| Device schema as JSON ports plus metadata | Aligns with the planned equipment and port tables; keep StageBay's own schema | Equipment Database |
| Validation of connector compatibility | Native rule table (XLR to XLR, TRS to TRS, adapters flagged) with golden tests | Audio, Technical Documentation |

## 4. Decision
**Not integrated.** Different stack (Next.js and Prisma) from StageBay's Rust and Leptos, no licence file, a 2025 snapshot and small size (**VERIFIED** by listing). Use as a UX reference when the Signal-flow designer is built.

## 5. Maintenance, security
Low activity (2025-11-09 latest in this clone). `axios`, Next.js 14.0.4 are pinned old versions (**VERIFIED** in `package.json`), so a security review would be needed for any reuse. None planned.

## 6. Priority
P4.
