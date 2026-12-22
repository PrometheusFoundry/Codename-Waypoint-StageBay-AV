# python-mvr (pymvr)

Owner: GIDEON audit thread. Date: 2026-12-22. Status: PROPOSED. Docs only.
Upstream: `open-stage/python-mvr`, audited at `9bbcabc` (2026-08-23), pymvr 1.0.7. Read-only shallow clone; nothing executed.
Depth: structural survey. Labels: **VERIFIED** (seen in clone) / **UNVERIFIED**.

## 1. What it is
Python reader and writer for MVR (My Virtual Rig, DIN SPEC 15801): a ZIP with `GeneralSceneDescription.xml`, 3D files and GDTF files, describing a lighting and staging rig with layers, fixtures, trusses, supports, video screens, projectors, positions, DMX addresses, networks and protocols.
- ~2,100 lines, two modules (`__init__.py`, `value.py`). **VERIFIED**
- ~50 classes: `GeneralSceneDescription` (+ Writer), `Layer`, `GroupObject`, `Fixture`, `Truss`, `Support`, `VideoScreen`, `Projector`, `SceneObject`, `Symdef`, `Geometry3D`, `FocusPoint`, `Address`, `Network`, `Protocol`, `Mapping`, `Matrix`, `Color`. **VERIFIED**
- Changelog: 1.0.6 stopped scaling in `Matrix` (consumer must scale); 1.0.5 made `Addresses` plural (breaking); required-node enforcement on write. **VERIFIED**

## 2. Licence
MIT, copyright vanous. **VERIFIED**. This closes an open question: `docs/research/integration-strategy.md` recorded "MVR repository licence unfound".

## 3. Useful functionality
| Item | Use in StageBay | Department |
|---|---|---|
| Fixture list with layer, position matrix, DMX address, universe, GDTF reference | Import a lighting plot as equipment plus patch; export patch for visualizers | Lighting, Equipment DB, AV Networking |
| Truss and Support objects with matrices | Rigging inventory and positions, weights from GDTF | Staging / Rigging |
| VideoScreen and Projector objects | LED wall and projector placement for the LED wall and mapping modules | LED Walls, Video |
| Network and Protocol nodes | Network documentation (IP, protocol per fixture group) | AV Networking |
| Round-trip rules (preserve `UserData`, required-node checks) | Pattern for a lossless importer | Technical Documentation |

## 4. Integration
Native Rust adapter (`crates/mvr`, shares the zip and XML guards with `crates/gdtf`). Imports are staged, diffed and reviewed like pull sheets (CLAUDE.md "imports are staged"). Export is optional and second. 3D geometry files (3DS, glTF) are carried as opaque attachments; StageBay does not edit them. Matrices are in millimetres (**UNVERIFIED**: confirm against the DIN SPEC and `Matrix` code before use) and must go through the explicit unit-conversion layer.
CADcraft remains the drawing environment; an MVR import does not create or edit DWG.

## 5. Maintenance, security
Same maintainer and cadence as pygdtf; spec churn is the main risk. ZIP and XML hardening as for GDTF. Python >= 3.8; dependencies not enumerated (**UNVERIFIED**). crates.io `mvr` 0.2.1 was last updated 2018 and is not a candidate.

## 6. Decision
Native port. Priority P1 (together with GDTF). Preserve existing drawing and takeoff flows untouched.
