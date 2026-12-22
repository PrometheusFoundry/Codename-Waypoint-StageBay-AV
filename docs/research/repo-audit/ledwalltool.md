# ledwalltool

Owner: GIDEON audit thread. Date: 2026-12-22. Status: PROPOSED. Docs only.
Upstream: `samandrsn/ledwalltool` (Swift macOS app), MIT. Re-cloned read-only on 2026-12-22: HEAD is still `58f0cfa`, the commit the existing port and parity matrix cite. **VERIFIED**
This repository was already studied in depth. This file adds no new reading; it points at the evidence and records the decision.

## Where the work is
- Audit: `docs/research/software-audits/ledwalltool.md`.
- Parity matrix (36 rows, DONE / PLANNED / EXTERNAL / DROPPED): `docs/design/ledwalltool-parity-matrix-2026-12-20.md`.
- Code: `crates/ledwall` (panels and processors catalog, routing, power, labels, pixel map, CSV and `.ledwall` import) and `apps/desktop-ui/src/ledwall_ui.rs`. Status: `docs/handoffs/gideon-ledwall-status-2026-12-22.md`.
- Licence: MIT, notice carried in `docs/third-party`. **VERIFIED**

## Decision
Already native (class C, ported). Nothing to add from this audit except: the remaining PLANNED rows (breakout BOM, feeder size, pixel map export, PDF drawing set) stay with the LED wall thread. Watch two cross-links the new repos create: MVR `VideoScreen` objects and SoundDocs-style pixel maps should feed the existing LED wall model, never a second one.
