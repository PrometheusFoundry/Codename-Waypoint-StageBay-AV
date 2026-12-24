# Handoff: AV OFFICE device catalogue in the Gear library (slice L5)

Owner: Claude (project thread). Date: 2026-12-24. Scope: put the whole AV OFFICE device
library, with ports, cards, lenses and rack data, inside StageBay, and update the parity status.

## Files
- `scripts/avoffice-library/extract.mjs`: reads the author's own AV OFFICE bundle, runs only the
  catalogue statements in a bare VM, writes specs (no positions, colours, images).
- `crates/library/data/avoffice-catalog.json`: 431 devices, 45 cards, about 680 KB.
- `crates/library/src/avoffice.rs`: maps the catalogue to `DeviceModel`; `read_port` types each
  port word, marking label-only readings `confirmed: false`.
- `crates/library/src/lib.rs`: new families (Fibre, Analog, AudioDigital, Control, LedData),
  connectors (15 more), categories (16 more), `Slot::accepts_card`, `Slot::default_card`,
  `default_config`, `DeviceModel::description/weight_g`.
- `crates/library/src/gear_link.rs`: `models()` = built-in templates + catalogue.
- `apps/desktop-ui/src/gear_catalog.rs`, `gear_ui.rs`, `i18n_en.rs`: kind filter and labels, shipped
  cards on add, slot choice uses `accepts_card`.
- `docs/design/avoffice-imc-parity-status-2026-12-24.md`: updated parity status.

## Decisions
- Ports tied to a slot in the source are the ports of that slot's shipped card, so they are not
  copied as fixed ports; cards carry them (no duplicates when a card is chosen).
- Fibre mode, USB type and fibre ferrule are not in the catalogue: generic Fibre and USB families
  and connectors, never an adapter for a generic end.
- Reserved nothing in the database: no migration. Catalogue models are read-only data; placement
  still stores the model id in the gear JSON.

## Checks
- `cargo test -p cablepath-library`: 23 + 4 + 3 passed (8 new catalogue tests). VERIFIED.
- `cargo clippy -p cablepath-library --all-targets -D warnings`: clean. VERIFIED.
- `cargo test -p cablepath-desktop-ui --test gear_ui --test i18n`: 8 and 7 passed. VERIFIED.
- Tauri crate, wasm32 build, real window, Windows, macOS: NOT RUN (no GTK or wasm target here).
  Clippy on desktop-ui: NOT RUN (known failure in rigging_ui.rs on main).

## Known issues
- The "Ajouter un appareil" form shows one dropdown of all 450+ models; the catalogue block above
  it has search and filter. A grouped dropdown is a UI follow-up.
- Catalogue figures are snapshot values, not datasheets (source line on every model).
- 22 slotted devices keep their cards but the slot selectors do not show the shipped card as
  selected (the form starts empty; the catalogue "add" uses the shipped cards).

## Next
Per-port resolution and reference frequency (A11), matrix routing (A8), licence lines (A14),
Smode bridge script text (M19), then panel-to-panel links through the shared project database.

## Storage & Cleanup Report
- Disk space before session: 60 GB free of 252 GB (14% used).
- Disk space after session: 55 GB free (approximate, cloud allowance).
- Storage recovered: NOT RUN (no cleanup needed yet).
- Build artifacts removed: none.
- Remaining oversized directories: `target` is 5.5 GB at the end of this slice (over the 5 GB flag; kept, rebuilds take 5 to 10 minutes).
- Cleanup actions intentionally skipped: none beyond the policy.
- Recommended: delete test executables over 20 MB under `target/debug/deps` between runs.
