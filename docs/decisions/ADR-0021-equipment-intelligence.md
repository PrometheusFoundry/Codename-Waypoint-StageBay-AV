# ADR-0021: Equipment intelligence and compatibility

- Status: ACCEPTED (owner approved 2027-01-01). Plan only: no code yet.
- Date: 2027-01-01.

## Context
Ideas phase 1: one device record, port-level signal flow, a compatibility
engine, rack links, and a dependency graph. The repo already holds most pieces
in separate crates (read 2027-01-01 at main 3adfa87; tests not run for this ADR).

## What exists (do not duplicate)
- `gear::Item`: project device instance. Modules with `Port { id, label, signal, dir, connector }`,
  `PowerSpec { draw_w, capacity_w, source }` (None = unknown, never zero), per-port `PortInfo`
  (ip, resolution, rate), matrix `routes`, `LibraryRef`. `Patch` joins two `End { item, port }`
  with an optional takeoff cable id.
- `equipment::EquipmentType`: library type built from GDTF (weight g, body mm, modes). No ports.
- `avolib`: AV OFFICE device and LED tile spec data. `rack`: placements. `ipplan`: networks.
- `signalflow`: device-to-device links and length limits supplied by the caller.

## Gaps
1. `signal` and `connector` are free text, so "HDMI" and "hdmi " cannot be checked reliably.
2. `signalflow::Link` is device-level; it does not use `gear::Patch` port ends.
3. No weight, size, rack height or datasheet reference on `gear::Item`; these live in `equipment`/`avolib`.
4. No compatibility rules, no findings model shared across crates, no dependency graph.

## Decision (proposed)
1. `gear::Item` stays the single project-level device record. `equipment` and `avolib` stay catalogue
   sources that fill it through `LibraryRef`; no second device type is added.
2. Add optional, sourced fields to the record: physical (weight g, size mm, rack U), datasheet reference,
   and per-port normalized `signal_kind` and `connector_kind` alongside the user's typed text (typed text
   kept as raw). Each value carries a source; unknown stays unknown.
3. `signalflow` reads `gear::Patch` port ends. Checks: direction, connector, format, port already used.
   Length limits remain caller data; no built-in limit is invented.
4. New pure crate `compat`: rules as versioned data (rule id, version, inputs), findings at
   Error / Warning / Information / Accepted exception, with reviewer history on exceptions.
5. `rack` and `ipplan` consume the device record; their findings use the same finding type.
6. New pure crate `depgraph`: edges device to patch, cable takeoff, rack, power, network, LED. A device
   change marks dependents "needs review". It never rewrites their values.

## Non-goals
Simulation, network health, documentation generator, UI (later ADRs). No GPL/AGPL code
(EasySchematic and SoundDocs are AGPL: ideas only). No runtime dependency on Gideon.

## Acceptance (per step)
Synthetic fixtures only. Deterministic output. Migration for any stored field. Report checks not run.

## Steps
0 this ADR. 1 typed kinds plus physical fields. 2 port-level signal flow. 3 `compat`. 4 rack links. 5 `depgraph`.

## Amendment 2027-01-01: identity, physical detail, standards (slice A)
Owner approved the plan for the designer, racks and equipment fields on 2027-01-01.
`gear::Item` (still the only device record) gains, all optional and unknown-stays-unknown:
- `identity`: serial, asset ID, firmware, image reference (text, never generated). Two items cannot share a non-empty serial or asset ID (case-insensitive).
- `physical` gains front and rear clearance (mm), mounting, orientation, cooling. A stated size, weight or rack height must be above zero.
- `standards`: list of stated standards (HDCP, Dante, NDI, AES67, SDI, HDMI, DisplayPort, Art-Net, sACN, OSC, MIDI, GPIO, timecode). Absent means not stated, never "not supported".
No SQL migration: the gear document is stored as JSON and every new field has a serde default, so old projects load unchanged.
Not in this slice: EDID (raw file kept as imported, only fixture-proven fields parsed; next step), UI forms, rack checks that read these fields (slice B), designer (slice C).

### EDID (slice A, step 2)
`gear::edid::parse` reads a 128-byte EDID base block (a 256-byte file is accepted, the extension block is ignored). It refuses a wrong size, header or checksum. It reads only maker letters, product code, the monitor name and the first detailed timing (active pixels and refresh); nothing else is read or guessed. The raw block is kept as hex on `Item.edid`. Reading from a file or pasted hex dump is `parse` / `parse_hex`; a file picker and the compat rule that compares EDID resolution with a port's resolution come later. Tests use a synthetic block only; a real device block from the owner is still wanted as a fixture.

### Rack limits (slice B, step 1)
`Rack` gains optional `depth_mm` and `max_load_g` (`Racks::set_limits`, zero refused). `compat::evaluate_racks` adds COMPAT-RACK-WEIGHT (Error over the limit; Information when unstated device weights make the total a lower bound), COMPAT-RACK-DEPTH (Error, device deeper than the rack) and COMPAT-RACK-CLEARANCE (Warning, rear clearance does not fit behind the device). A figure that is not stated is never compared. Front clearance is checked once the rack states its free front space (see "Rack front space"). The rack panel has fields for depth (mm) and load (kg, stored as whole grams).

### Rack power (slice B, step 2)
`Rack.max_power_w` is optional (`Racks::set_max_power`, zero refused). COMPAT-RACK-POWER: Error when the stated `draw_w` of placed devices exceeds it; Information when some devices have no stated draw, so the total is a lower bound. Nothing is compared when the limit is not stated. Device draw is the figure on `Item.power`; it is never read as zero.

### Rack front space (slice B, step 3)
`Rack.front_space_mm` is optional: the free space in front of the mounting rails (`Racks::set_front_space`, zero refused). COMPAT-RACK-FRONT (Warning): a placed device whose stated `clearance_front_mm` is larger than that space. Nothing is compared unless both figures are stated.
