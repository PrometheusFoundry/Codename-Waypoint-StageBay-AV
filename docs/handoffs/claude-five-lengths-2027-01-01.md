# Handoff: five lengths (slice 4 of cable IDs, routes and exports)

Owner: Claude (cloud session). Date: 2027-01-01.

## Scope
`cablepath_export::five_lengths(result)`: measured, routing allowance (non-slack rules), slack,
required (final), standard stock, read only from the calculation result (nothing calculated or
filled; unresolved = empty/null). XLSX gets a last sheet "Five lengths" (display + exact µm);
JSON gets `five_lengths[]`. Screen details fold: not built (UI owned by the navigation thread).

## Checks
- `cargo test -p cablepath-export`: PASSED (VERIFIED, cloud), including measured + allowance + slack = required.
- `cargo check -p cablepath-app-core --tests`: PASSED. Windows run: NOT RUN.

## Remaining
Simple CSV/PDF "slack" column (changes golden headers, separate slice), override history in JSON,
label templates v2, SVG, PNG (pick rasterizer; check licence and offline).

## Storage & Cleanup Report
NOT RUN (cloud session, no measurement). Nothing removed; target/ kept.
