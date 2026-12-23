# Slice L1: video device library and connection rules

Owner: slice L thread. Date: 2026-12-22. Matrix rows: A4, A5, A6, A7, A9 (data side), A12, A13, A15 (logic).

## Scope
New pure crate `crates/library` (no UI, no persistence, no network):
- `DeviceModel`: typed ports (family, connector, direction, `confirmed` flag), card slots and cards, lenses, rack units, source reference.
- `resolve`: ports of a configured device (card ports prefixed by slot, slot tag check, lens check).
- `connect`: OUT to IN, same cable family, adapter reported for a different connector (HDMI/Mini HDMI/DVI-D, fibre LC/SC, RJ45/etherCON, USB-A/C), fibre mode mismatch and cross-family refused with a reason.
- `diagram`: sub-diagrams VIDEO, NETWORK, SYNCHRO, AUDIO/TIMECODE, USB, POWER from master wires, parallel wires grouped per device pair.
- `builtin`: 7 generic templates authored for StageBay. No vendor models, nothing copied from AV OFFICE.

## Checks
- `cargo test -p cablepath-library`: 10 passed. `cargo clippy -p cablepath-library --all-targets -D warnings`: clean. VERIFIED.
- Workspace-wide build, UI and Windows/macOS: NOT RUN.

## Decisions / known limits
- No migration used (34 to 37 stay free): persistence of placed devices is the next slice.
- Real maker models are not included: needs a datasheet source per port; unpublished ports stay `confirmed: false`.
- Adapter table is a small authored list; HDMI to DVI note says audio is not carried. Not claimed beyond tests.

## Next step
L2: wire `connect` into `gear::check_patch` (adding the adapter to the gear list), store placed device configs (migration 34), and a Library page. UI is reskinned later, keep edits minimal.
