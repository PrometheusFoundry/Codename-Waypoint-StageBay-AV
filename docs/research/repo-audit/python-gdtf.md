# python-gdtf (pygdtf)

Owner: GIDEON audit thread. Date: 2026-12-22. Status: PROPOSED. Docs only.
Upstream: `open-stage/python-gdtf`, audited at `5252bcc` (2026-08-23), pygdtf 1.4.5. Read-only shallow clone; nothing executed.
Depth: structural survey (licence, manifest, module list, class list, changelog, test layout). Not a line-by-line read. Evidence labels: **VERIFIED** = seen in the clone; **UNVERIFIED** = not seen.

## 1. What it is
Python parser and writer for GDTF (General Device Type Format, DIN SPEC 15800), the ZIP plus XML fixture description used by Vectorworks, MA, Capture, Blender DMX and others.
- ~4,300 lines in `pygdtf/` (`base_node.py`, `geometries.py`, `dmxbreak.py`, `macro.py`, `protocols.py`, `properties.py`, `revisions.py`, `value.py`, `utils/`), 34 classes in `__init__.py`. **VERIFIED**
- Changelog says "Full support for GDTF 1.2" (1.4.0), initial writer (1.4.0), 32-bit channels and geometry helpers (1.4.3 to 1.4.5). **VERIFIED**
- Tests and `AttributeDefinitions.xml` ship in the repo. **VERIFIED**

## 2. Licence
MIT, copyright "Open Stage" (LICENSE and file headers). **VERIFIED**. Permits porting with the notice kept. StageBay's own licence is still an open decision (see `docs/research/architecture-analysis.md` section 8), but MIT imposes nothing on it.

## 3. Useful functionality
| Item | Use in StageBay | Department |
|---|---|---|
| Fixture type model: modes, DMX channels, logical channels, channel functions, geometries, weight, power, physical size | Equipment database rows with real channel counts, weight, wattage, dimensions | Equipment DB, Lighting, Power, Rigging |
| Geometry tree helpers (1.4.3) | Rigging load and position data per fixture | Staging / Rigging |
| DMX modes and break/offset | Patch footprint per mode, universe fill check | Lighting, AV Networking |
| Writer (1.4.0+) | Export StageBay-defined devices as GDTF (optional) | Equipment DB |

## 4. Reuse and integration
- **Native, Rust port** (recommended). The format is a public spec; the Python is MIT and about 4k lines. A `crates/gdtf` adapter would sit behind the existing "external formats behind adapters" rule: ZIP plus XML in, plain structs out, no I/O in the domain.
- Not a runtime dependency: Python must not ship with StageBay. An external `pygdtf` process is rejected (offline, install weight).
- Existing crates.io `gdtf` 0.3.0 (updated 2026-08-11, 6,858 downloads) and `gdtf-share` 0.5.3 exist. Their licence and GDTF coverage are **UNVERIFIED** (the registry listing showed no licence field). Vet before choosing between wrapping and porting.
- GDTF Share (the public fixture library) has its own terms, **UNVERIFIED**. StageBay must work with user-supplied `.gdtf` files and never scrape or bundle the library.

## 5. Maintenance and compatibility
Single maintainer (vanous) with Open Stage; active 2025 to 2026 (**VERIFIED** by dates). Breaking changes happen in minor versions (see python-mvr changelog 1.0.5). Python >= 3.8 declared. Pin a spec version (1.2) and keep golden fixtures.

## 6. Security
Archives are ZIP plus XML: guard against zip bombs, path traversal, XML entity expansion and oversized files. Treat as untrusted data (CLAUDE.md rule). Dependencies of pygdtf were not enumerated (**UNVERIFIED**).

## 7. Decision
Native port (class A, file interoperability). Priority P1. Preserve: current inventory and LED wall equipment tables unchanged; GDTF rows land as new, source-referenced records.
