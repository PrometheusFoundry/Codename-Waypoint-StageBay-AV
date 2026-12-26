//! Staged import of an AV OFFICE project into the Gear model (ADR-0014, slice I).
//!
//! `preview` is pure and never changes anything; `apply` adds exactly what the preview
//! listed. Repeatable: items are keyed `avo-<node id>`, so a second import of the same file
//! adds nothing and reports the items as already present.
//!
//! AV OFFICE files carry no signal type or direction for a port (they live in the app's
//! built-in library). Direction is therefore taken only from how a cable is drawn
//! (source end = output, target end = input, the app's own out-to-in rule), signal and
//! connector stay empty, and the report says how many ports have no signal. Ports that no
//! cable or address touches are not invented.

use cablepath_avoffice::{Project, Warning};
use cablepath_gear::{Dir, End, Gear, Item, Module, Patch, Port};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    pub new_items: Vec<Item>,
    /// Ids already in the project, left untouched.
    pub already_present: Vec<String>,
    pub patches: Vec<Patch>,
    /// Cables that could not be staged, with the reason.
    pub rejected: Vec<(String, String)>,
    /// Ports staged with no signal type (library data not in the file).
    pub ports_without_signal: usize,
    pub reader_warnings: Vec<Warning>,
}

pub fn item_id(node_id: &str) -> String {
    format!("avo-{node_id}")
}

pub fn preview(p: &Project, existing: &Gear) -> Preview {
    // Port directions from cables, per node.
    let mut dir: BTreeMap<(&str, &str), Dir> = BTreeMap::new();
    for e in &p.edges {
        for (n, port, d) in [
            (&e.source, &e.source_port, Dir::Out),
            (&e.target, &e.target_port, Dir::In),
        ] {
            dir.entry((n.as_str(), port.as_str()))
                .and_modify(|x| {
                    if *x != d {
                        *x = Dir::Io;
                    }
                })
                .or_insert(d);
        }
    }
    let mut out = Preview {
        new_items: Vec::new(),
        already_present: Vec::new(),
        patches: Vec::new(),
        rejected: Vec::new(),
        ports_without_signal: 0,
        reader_warnings: p.warnings.clone(),
    };
    let mut staged = Gear {
        items: existing.items.clone(),
        patches: existing.patches.clone(),
        diagram_pos: existing.diagram_pos.clone(),
    };
    for n in &p.nodes {
        let id = item_id(&n.id);
        if existing.item(&id).is_some() {
            out.already_present.push(id);
            continue;
        }
        let mut ports: Vec<Port> = Vec::new();
        let mut names: Vec<String> = n.ports.iter().map(|x| x.port.clone()).collect();
        for (&(node, port), _) in dir.range((n.id.as_str(), "")..) {
            if node != n.id {
                break;
            }
            if !names.iter().any(|x| x == port) {
                names.push(port.to_string());
            }
        }
        names.sort();
        for port in names {
            let d = dir.get(&(n.id.as_str(), port.as_str())).copied();
            let data = n.ports.iter().find(|x| x.port == port);
            // Keep only ports that something touches: a cable, an address, a name or a resolution.
            if d.is_none()
                && data.is_none_or(|x| x.ip.is_none() && x.name.is_none() && x.resolution.is_none())
            {
                continue;
            }
            out.ports_without_signal += 1;
            ports.push(Port {
                id: port.clone(),
                label: data
                    .and_then(|x| x.name.clone())
                    .unwrap_or_else(|| port.clone()),
                signal: String::new(),
                dir: d.unwrap_or(Dir::Io),
                connector: String::new(),
            });
        }
        let ip = n
            .ports
            .iter()
            .find_map(|x| x.ip.clone())
            .unwrap_or_default();
        let mut notes = format!("AV OFFICE library id: {}", n.library_id);
        for x in &n.ports {
            if let Some(a) = &x.ip {
                notes.push_str(&format!("; {} {}", x.port, a));
            }
        }
        let item = Item {
            id: id.clone(),
            name: if n.label.is_empty() {
                n.library_id.clone()
            } else {
                n.label.clone()
            },
            group: n.section.clone(),
            ip,
            notes,
            modules: if ports.is_empty() {
                Vec::new()
            } else {
                vec![Module {
                    id: "M1".into(),
                    name: "AV OFFICE".into(),
                    ports,
                }]
            },
            ..Item::default()
        };
        staged.items.push(item.clone());
        out.new_items.push(item);
    }
    for e in &p.edges {
        let from = End {
            item: item_id(&e.source),
            port: e.source_port.clone(),
        };
        let to = End {
            item: item_id(&e.target),
            port: e.target_port.clone(),
        };
        match staged.add_patch(from.clone(), to.clone(), "") {
            Ok(()) => out.patches.push(Patch {
                from,
                to,
                cable: String::new(),
                adapter: String::new(),
            }),
            Err(why) => out.rejected.push((e.id.clone(), why)),
        }
    }
    out
}

/// Add what the preview listed. Items already present were never in the preview.
pub fn apply(pv: &Preview, gear: &mut Gear) {
    for it in &pv.new_items {
        if gear.item(&it.id).is_none() {
            gear.items.push(it.clone());
        }
    }
    for p in &pv.patches {
        if gear
            .patches
            .iter()
            .all(|q| q.from != p.from || q.to != p.to)
        {
            gear.patches.push(p.clone());
        }
    }
}

// ---------------------------------------------------------------------------
// Racks, networks and LED screens (slice I, part 2)
// ---------------------------------------------------------------------------

use cablepath_domain::Length;
use cablepath_ipplan::{IpPlan, Network as IpNetwork};
use cablepath_ledwall::{LedProject, PanelSpec, Wall};
use cablepath_rack::{Content, Face, Placement, Rack as RackDoc, Racks};

/// Id given to a rack imported from AV OFFICE (stable, so a second import adds nothing).
pub fn rack_id(avo_id: &str) -> String {
    format!("avo-rack-{avo_id}")
}

/// Id given to an imported network.
pub fn network_id(avo_id: &str) -> String {
    format!("avo-net-{avo_id}")
}

/// A screen of the file that became an LED wall (the tile is in the avolib table).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WallImport {
    /// Stable id of the screen (`avo-screen-<id>`), used for skipping.
    pub id: String,
    pub wall: Wall,
    pub panel: PanelSpec,
    /// Removed tiles of the screen that were NOT applied (the file's cell origin is unverified).
    pub removed_tiles_not_applied: usize,
}

pub fn screen_id(avo_id: &str) -> String {
    format!("avo-screen-{avo_id}")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtraPreview {
    pub new_racks: Vec<RackDoc>,
    pub racks_present: Vec<String>,
    /// Racks left out, with the reason (id, why).
    pub racks_rejected: Vec<(String, String)>,
    /// Device slots of the new racks that were placed.
    pub slots_placed: usize,
    /// Device slots that were not placed, each with the reason.
    pub slots_unplaced: Vec<String>,
    pub new_networks: Vec<IpNetwork>,
    pub networks_present: Vec<String>,
    /// Network ids whose range was read from a three-number prefix and taken as /24.
    pub networks_assumed_24: Vec<String>,
    pub networks_rejected: Vec<(String, String)>,
    pub new_walls: Vec<WallImport>,
    pub walls_present: Vec<String>,
    /// Screens left out, with the reason (name, why).
    pub screens_rejected: Vec<(String, String)>,
}

/// The range of an AV OFFICE network: a full `a.b.c.d/len` as is, or a prefix `a.b.c`
/// (a trailing dot is tolerated) which is read as that /24. The second flag says the /24
/// was assumed.
fn network_range(prefix: &str) -> Option<(String, bool)> {
    let p = prefix.trim().trim_end_matches('.');
    if p.contains('/') {
        return cablepath_ipplan::parse_cidr(p).map(|_| (p.to_string(), false));
    }
    let parts: Vec<&str> = p.split('.').collect();
    if parts.len() == 3 && parts.iter().all(|x| x.parse::<u8>().is_ok()) {
        return Some((format!("{p}.0/24"), true));
    }
    None
}

/// Place the slots of one file rack. `gear` must already hold the imported devices.
fn place_slots(
    p: &Project,
    r: &cablepath_avoffice::Rack,
    id: &str,
    staged: &mut Racks,
    gear: &Gear,
    out: &mut ExtraPreview,
) {
    let units = i64::from(staged.rack(id).map_or(0, |x| x.units));
    for (n, sl) in r.slots.iter().enumerate() {
        let (lib, content) = if sl.node_id.is_empty() {
            let name = cablepath_avolib::device_name(&sl.library_id)
                .unwrap_or(sl.library_id.as_str())
                .to_string();
            (sl.library_id.clone(), Content::Accessory(name))
        } else {
            let lib = p
                .nodes
                .iter()
                .find(|x| x.id == sl.node_id)
                .map(|x| x.library_id.clone())
                .unwrap_or_default();
            (lib, Content::Device(item_id(&sl.node_id)))
        };
        let label = match &content {
            Content::Device(d) => d.clone(),
            Content::Accessory(a) => a.clone(),
        };
        let height = match cablepath_avolib::rack_units(&lib) {
            None => {
                out.slots_unplaced.push(format!(
                    "{label} : hauteur inconnue (mod\u{e8}le \u{ab}\u{a0}{lib}\u{a0}\u{bb} absent de la table)"
                ));
                continue;
            }
            Some(0) => {
                out.slots_unplaced
                    .push(format!("{label} : ne se monte pas en baie selon la table"));
                continue;
            }
            Some(h) => i64::from(h),
        };
        if sl.bay > 0 {
            out.slots_unplaced.push(format!(
                "{label} : baie lat\u{e9}rale {} non g\u{e9}r\u{e9}e",
                sl.bay
            ));
            continue;
        }
        let ru = units - sl.row - height + 1;
        if sl.row < 0 || ru < 1 {
            out.slots_unplaced.push(format!(
                "{label} : rang {} hors de la baie de {units} U",
                sl.row
            ));
            continue;
        }
        let (parts, slot) = match sl.half.as_str() {
            "left" => (2, 0),
            "right" => (2, 1),
            _ => (1, 0),
        };
        let pl = Placement {
            id: format!("avo-slot-{id}-{n}"),
            content,
            face: Face::Both,
            ru: u16::try_from(ru).unwrap_or(0),
            height: u16::try_from(height).unwrap_or(0),
            parts,
            slot,
        };
        match staged.place(id, pl, gear) {
            Ok(()) => out.slots_placed += 1,
            Err(why) => out.slots_unplaced.push(format!("{label} : {why}")),
        }
    }
}

/// `gear` is the equipment as it will be once the device import is applied, so slots can
/// be checked against the devices they hold.
pub fn preview_extra(
    p: &Project,
    racks: &Racks,
    plan: &IpPlan,
    gear: &Gear,
    led: &LedProject,
) -> ExtraPreview {
    let mut out = ExtraPreview {
        new_racks: Vec::new(),
        racks_present: Vec::new(),
        racks_rejected: Vec::new(),
        slots_placed: 0,
        slots_unplaced: Vec::new(),
        new_networks: Vec::new(),
        networks_present: Vec::new(),
        networks_assumed_24: Vec::new(),
        networks_rejected: Vec::new(),
        new_walls: Vec::new(),
        walls_present: Vec::new(),
        screens_rejected: Vec::new(),
    };
    let mut staged = racks.clone();
    for r in &p.racks {
        let id = rack_id(&r.id);
        if staged.rack(&id).is_some() {
            out.racks_present.push(id);
            continue;
        }
        let units = u16::try_from(r.units).unwrap_or(0);
        match staged.add_rack(&id, &r.name, units) {
            Ok(()) => {
                place_slots(p, r, &id, &mut staged, gear, &mut out);
                let rack = staged.rack(&id).unwrap().clone();
                out.new_racks.push(rack);
            }
            Err(why) => out.racks_rejected.push((r.id.clone(), why)),
        }
    }
    let mut staged_plan = plan.clone();
    for n in &p.networks {
        let id = network_id(&n.id);
        if staged_plan.network(&id).is_some() {
            out.networks_present.push(id);
            continue;
        }
        let Some((cidr, assumed)) = network_range(&n.prefix) else {
            out.networks_rejected.push((
                n.id.clone(),
                format!(
                    "le pr\u{e9}fixe \u{ab}\u{a0}{}\u{a0}\u{bb} n\u{2019}est pas une plage",
                    n.prefix
                ),
            ));
            continue;
        };
        match staged_plan.add_network(&id, &n.name, &cidr, None) {
            Ok(()) => {
                if assumed {
                    out.networks_assumed_24.push(id.clone());
                }
                out.new_networks
                    .push(staged_plan.network(&id).unwrap().clone());
            }
            Err(why) => out.networks_rejected.push((n.id.clone(), why)),
        }
    }
    let mut names: Vec<String> = led.walls.iter().map(|w| w.name.clone()).collect();
    for sc in &p.screens {
        let id = screen_id(&sc.id);
        if names.contains(&sc.name) {
            out.walls_present.push(id);
            continue;
        }
        let Some(t) = cablepath_avolib::tile(&sc.tile_id) else {
            out.screens_rejected.push((
                sc.name.clone(),
                format!(
                    "tuile \u{ab}\u{a0}{}\u{a0}\u{bb} absente de la table : aucun panneau invent\u{e9}",
                    sc.tile_id
                ),
            ));
            continue;
        };
        let (Ok(cols), Ok(rows)) = (u32::try_from(sc.cols), u32::try_from(sc.rows)) else {
            out.screens_rejected
                .push((sc.name.clone(), "dimensions invalides".into()));
            continue;
        };
        if cols == 0 || rows == 0 || cols > 500 || rows > 500 {
            out.screens_rejected
                .push((sc.name.clone(), "dimensions invalides".into()));
            continue;
        }
        names.push(sc.name.clone());
        out.new_walls.push(WallImport {
            id,
            wall: Wall::new(&sc.name, 0, cols, rows),
            panel: panel_spec(t),
            removed_tiles_not_applied: sc.removed_tiles,
        });
    }
    out
}

/// A panel type from a table tile. Marked as a catalog estimate; AV OFFICE gives one power
/// figure per tile, so maximum and average power are both that figure.
pub(crate) fn panel_spec(t: &cablepath_avolib::Tile) -> PanelSpec {
    PanelSpec {
        mfr: t.brand.to_string(),
        name: t.name.to_string(),
        px_w: t.px_w,
        px_h: t.px_h,
        width: Length::from_um(i64::from(t.width_um)),
        height: Length::from_um(i64::from(t.height_um)),
        depth: Length::from_um(i64::from(t.depth_um)),
        grams: t.weight_g,
        w_max: t.watts,
        w_avg: t.watts,
        max_per_port: t.per_data_port,
        max_per_power_link: t.per_power_circuit,
        verified: Some(false),
    }
}

/// Add what the preview listed, except the ids in `skip`.
pub fn apply_extra(
    pv: &ExtraPreview,
    skip: &[String],
    racks: &mut Racks,
    plan: &mut IpPlan,
    led: &mut LedProject,
) {
    for w in &pv.new_walls {
        if skip.contains(&w.id) || led.walls.iter().any(|x| x.name == w.wall.name) {
            continue;
        }
        let idx = match led
            .panel_types
            .iter()
            .position(|x| x.mfr == w.panel.mfr && x.name == w.panel.name)
        {
            Some(i) => i,
            None => {
                led.panel_types.push(w.panel.clone());
                led.panel_types.len() - 1
            }
        };
        let mut wall = w.wall.clone();
        wall.panel_type = idx;
        led.walls.push(wall);
    }
    for r in &pv.new_racks {
        if !skip.contains(&r.id) && racks.rack(&r.id).is_none() {
            racks.racks.push(r.clone());
        }
    }
    for n in &pv.new_networks {
        if !skip.contains(&n.id) && plan.network(&n.id).is_none() {
            plan.networks.push(n.clone());
        }
    }
}
