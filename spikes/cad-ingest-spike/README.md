# CAD ingestion spike (Phase 0)

Isolated, throwaway feasibility spike. It proves that a Rust DXF reader can, fully
offline, report:

- source checksum, byte size, DXF version, parser and spike version;
- `$INSUNITS` raw value, its meaning, and metres per drawing unit **only** when
  the unit is a supported linear unit (otherwise `unresolved`);
- layers, block references with insertion point, rotation, scale, and attribute
  tag/value pairs (equipment evidence);
- measured LINE / LWPOLYLINE / POLYLINE geometry on a chosen route layer, per
  segment (line or arc from bulge), with entity handle and layer as source
  reference;
- entities on the route layer it cannot measure (e.g. SPLINE), listed by handle
  with a warning instead of a guessed length.

It is not the production adapter. It does not do OCS/UCS/block transforms,
paper space viewports, xrefs, or DWG.

```sh
cargo test                     # 5 golden tests from fixtures/synthetic/dxf/EXPECTED.md
cargo run -- <file.dxf> [route-layer]   # prints a JSON report
```

Parser: [`dxf` 0.6.2](https://crates.io/crates/dxf) (MIT). Full dependency
tree is MIT/Apache-2.0/BSD/Zlib/Unlicense; see the format support matrix.
Sample output: `fixtures/synthetic/dxf/synthetic-ballroom-mm-r2018.report.json`.
