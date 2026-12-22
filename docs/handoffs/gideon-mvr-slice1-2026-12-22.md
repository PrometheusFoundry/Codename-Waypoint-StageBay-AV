# Handoff: MVR reader, slice 1

Owner: audit thread (cloud, Sonnet 5.5). Date: 2026-12-22. Status: PARTIALLY VERIFIED.

- **Scope:** `crates/mvr` (new, depends on `cablepath-gdtf`); `crates/gdtf` gained a shared, public hardened layer (`read_zip_entry`, `parse_xml`, `Node` with element text) and now resolves the five predefined XML entities and numeric references while refusing any other entity. Behaviour of `read_gdtf` is unchanged.
- **MVR output:** layers, items (fixture, truss, support, video screen, projector, scene object) with uuid, name, layer, group path, GDTF spec and mode, ids, raw and parsed 4x3 matrix, DMX addresses split into break, universe and slot, and whether the named GDTF file is in the archive.
- **Deliberately not done:** no unit conversion, no composition of group matrices (MVR units and matrix convention must be confirmed against the spec first), no 3D geometry, no symbol definitions, no network or mapping nodes, no staging or migration.
- **Checks (Linux cloud):** `cargo test -p cablepath-gdtf -p cablepath-mvr` all pass (gdtf 9 unit + 2 fixture, mvr 8); clippy and fmt run before commit. A text-entity bug was found by a test and fixed in the shared reader. Not run: any real MVR file, Windows, macOS, whole-workspace build.
- **Next step:** equipment-table migration plus a staged import diff that joins MVR items to GDTF fixture types; first confirm the MVR unit and matrix convention in the DIN SPEC. Check main for the next free migration number first.
