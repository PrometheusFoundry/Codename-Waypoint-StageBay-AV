//! Device library on top of the gear document (slice L2): place a library model
//! as a gear item, patch with OUT to IN and adapter detection, and read the
//! patches back as wires for the sub-diagrams. No new storage: placement is
//! kept in the gear JSON (`Item::library`, `Patch::adapter`).

use crate::diagram::Wire;
use crate::{
    Connect, Connector, DeviceModel, Dir, Family, PortSpec, avoffice, builtin, connect, resolve,
};
use cablepath_gear::{Dir as GDir, End, Gear, Item, LibraryRef, Module, Port};
use std::collections::BTreeMap;

/// The built-in generic templates, then the AV OFFICE catalogue.
pub fn models() -> Vec<DeviceModel> {
    let mut all = builtin::models();
    all.extend(avoffice::models());
    crate::overrides::current().apply(all)
}

/// Rack units the catalogue gives for a placed library model; `None` for a model that is not
/// rack mounted or an id that is not in the library (the height is then the user's to state).
pub fn rack_units_of(model_id: &str) -> Option<u16> {
    models()
        .iter()
        .find(|m| m.id == model_id)
        .and_then(|m| m.rack_units)
        .map(u16::from)
}

/// How many equal slots the rack width is split in for a placed library model (2 = half
/// width); 1 for a full-width or unknown model.
pub fn rack_parts_of(model_id: &str) -> u8 {
    models()
        .iter()
        .find(|m| m.id == model_id)
        .map(|m| m.rack_parts.max(1))
        .unwrap_or(1)
}

fn gdir(d: Dir) -> GDir {
    match d {
        Dir::In => GDir::In,
        Dir::Out => GDir::Out,
        Dir::Io => GDir::Io,
    }
}

fn to_port(id: &str, p: &PortSpec) -> Port {
    Port {
        id: id.into(),
        label: if p.confirmed {
            p.label.clone()
        } else {
            format!("{} (\u{e0} confirmer)", p.label)
        },
        signal: p.family.label().into(),
        dir: gdir(p.dir),
        connector: p.connector.label().into(),
    }
}

/// Place `model_id` in the gear document with the chosen cards and lens. Fixed ports go in
/// module `M1`; each card becomes its own module named after the slot and card.
pub fn place_device(
    gear: &mut Gear,
    id: &str,
    name: &str,
    model_id: &str,
    cards: BTreeMap<String, String>,
    lens: Option<String>,
) -> Result<(), String> {
    let model = models()
        .into_iter()
        .find(|m| m.id == model_id)
        .ok_or_else(|| format!("Mod\u{e8}le \u{ab}\u{a0}{model_id}\u{a0}\u{bb} inconnu."))?;
    let cfg = crate::Config {
        cards: cards.clone(),
        lens: lens.clone(),
    };
    let ports = resolve(&model, &cfg)?;
    gear.add_item(id, name)?;
    let item: &mut Item = gear.items.iter_mut().find(|i| i.id == id.trim()).unwrap();
    item.mfr = model.manufacturer.clone();
    item.model = model.name.clone();
    item.library = Some(LibraryRef {
        model: model.id.clone(),
        cards,
        lens,
    });
    let fixed: Vec<Port> = ports
        .iter()
        .filter(|p| !p.id.contains('/'))
        .map(|p| to_port(&p.id, &p.spec))
        .collect();
    if !fixed.is_empty() {
        item.modules.push(Module {
            id: "M1".into(),
            name: "Fixe".into(),
            ports: fixed,
        });
    }
    for (slot, card_id) in &cfg.cards {
        let card = model.cards.iter().find(|c| &c.id == card_id).unwrap();
        let ports: Vec<Port> = card
            .ports
            .iter()
            .map(|p| to_port(&format!("{slot}/{}", p.id), p))
            .collect();
        item.modules.push(Module {
            id: format!("S{slot}"),
            name: format!("{slot} : {}", card.name),
            ports,
        });
    }
    Ok(())
}

fn spec_of(gear: &Gear, e: &End) -> Option<PortSpec> {
    let (_, p) = gear.item(&e.item)?.port(&e.port)?;
    Some(PortSpec {
        id: p.id.clone(),
        label: p.label.clone(),
        dir: match p.dir {
            GDir::In => Dir::In,
            GDir::Out => Dir::Out,
            GDir::Io => Dir::Io,
        },
        family: Family::from_label(&p.signal)?,
        connector: Connector::from_label(&p.connector)?,
        confirmed: true,
        note: String::new(),
    })
}

/// Patch `from` to `to`. Returns the adapter name when the connectors differ. Ports that
/// are not library ports (free-text signals) keep the plain gear rules.
pub fn patch(gear: &mut Gear, from: End, to: End, cable: &str) -> Result<Option<String>, String> {
    gear.check_patch(&from, &to)?;
    let adapter = match (spec_of(gear, &from), spec_of(gear, &to)) {
        (Some(a), Some(b)) => match connect(&a, &b) {
            Connect::Direct => None,
            Connect::NeedsAdapter(ad) => Some(ad.name),
            Connect::Refused(r) => return Err(r),
        },
        _ => None,
    };
    gear.add_patch(from, to, cable)?;
    if let Some(a) = &adapter {
        gear.patches.last_mut().unwrap().adapter = a.clone();
    }
    Ok(adapter)
}

/// One patch seen from a port of the rear panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RearLink {
    /// Index in `Gear::patches`, for `Gear::remove_patch`.
    pub patch: usize,
    pub other: End,
    pub cable: String,
    pub adapter: String,
}

/// A connector of the rear panel and what is plugged in it (AV OFFICE parity A20, data side).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RearPort {
    pub port: String,
    pub module: String,
    pub label: String,
    pub signal: String,
    pub connector: String,
    pub dir: GDir,
    pub links: Vec<RearLink>,
}

/// Every port of `item`, in the device's own order. Empty for an unknown item.
pub fn rear_ports(gear: &Gear, item: &str) -> Vec<RearPort> {
    let Some(i) = gear.item(item) else {
        return Vec::new();
    };
    i.ports()
        .map(|(m, p)| {
            let here = End {
                item: i.id.clone(),
                port: p.id.clone(),
            };
            let links = gear
                .patches
                .iter()
                .enumerate()
                .filter_map(|(n, x)| {
                    let other = if x.from == here {
                        &x.to
                    } else if x.to == here {
                        &x.from
                    } else {
                        return None;
                    };
                    Some(RearLink {
                        patch: n,
                        other: other.clone(),
                        cable: x.cable.clone(),
                        adapter: x.adapter.clone(),
                    })
                })
                .collect();
            RearPort {
                port: p.id.clone(),
                module: m.name.clone(),
                label: p.label.clone(),
                signal: p.signal.clone(),
                connector: p.connector.clone(),
                dir: p.dir,
                links,
            }
        })
        .collect()
}

/// A patch that would be accepted from a given port.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    /// The end on the other device.
    pub other: End,
    pub from: End,
    pub to: End,
    /// Adapter the patch would need.
    pub adapter: Option<String>,
}

/// Ports of other devices that `at` can be patched to now, output side first.
pub fn patch_targets(gear: &Gear, at: &End) -> Vec<Target> {
    let adapter_for = |from: &End, to: &End| -> Option<Option<String>> {
        gear.check_patch(from, to).ok()?;
        match (spec_of(gear, from), spec_of(gear, to)) {
            (Some(a), Some(b)) => match connect(&a, &b) {
                Connect::Direct => Some(None),
                Connect::NeedsAdapter(ad) => Some(Some(ad.name)),
                Connect::Refused(_) => None,
            },
            _ => Some(None),
        }
    };
    gear.items
        .iter()
        .filter(|i| i.id != at.item)
        .flat_map(|i| {
            i.ports().map(|(_, p)| End {
                item: i.id.clone(),
                port: p.id.clone(),
            })
        })
        .filter_map(|other| {
            let (from, to, adapter) = match adapter_for(at, &other) {
                Some(a) => (at.clone(), other.clone(), a),
                None => (other.clone(), at.clone(), adapter_for(&other, at)?),
            };
            Some(Target {
                other,
                from,
                to,
                adapter,
            })
        })
        .collect()
}

/// Adapters the gear list must carry, counted by name.
pub fn adapters(gear: &Gear) -> BTreeMap<String, u32> {
    let mut m = BTreeMap::new();
    for p in gear.patches.iter().filter(|p| !p.adapter.is_empty()) {
        *m.entry(p.adapter.clone()).or_insert(0) += 1;
    }
    m
}

/// Patches between library ports as wires for the sub-diagrams.
pub fn wires(gear: &Gear) -> Vec<Wire> {
    gear.patches
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            let a = spec_of(gear, &p.from)?;
            Some(Wire {
                id: if p.cable.is_empty() {
                    format!("P{}", i + 1)
                } else {
                    p.cable.clone()
                },
                from_device: p.from.item.clone(),
                from_port: p.from.port.clone(),
                to_device: p.to.item.clone(),
                to_port: p.to.port.clone(),
                family: a.family,
            })
        })
        .collect()
}

/// Take `item` out of diagram `diagram`: forget its hand-placed spot there and remove the
/// patches that touch it and are drawn there (every patch of the device for MASTER).
pub fn remove_from_diagram(gear: &mut Gear, diagram: crate::Diagram, item: &str) {
    let keep: Vec<bool> = gear
        .patches
        .iter()
        .map(|p| {
            let drawn_here = diagram == crate::Diagram::Master
                || spec_of(gear, &p.from).is_some_and(|s| s.family.diagram() == diagram);
            !(drawn_here && (p.from.item == item || p.to.item == item))
        })
        .collect();
    let mut keep = keep.into_iter();
    gear.patches.retain(|_| keep.next().unwrap_or(true));
    if let Some(m) = gear.diagram_pos.get_mut(diagram.label()) {
        m.remove(item);
        if m.is_empty() {
            gear.diagram_pos.remove(diagram.label());
        }
    }
}

/// Remove every patch of `family` between devices `a` and `b` (the link drawn in a diagram).
pub fn remove_link(gear: &mut Gear, a: &str, b: &str, family: Family) {
    let keep: Vec<bool> = gear
        .patches
        .iter()
        .map(|p| {
            let ends = (p.from.item == a && p.to.item == b) || (p.from.item == b && p.to.item == a);
            !(ends && spec_of(gear, &p.from).is_some_and(|s| s.family == family))
        })
        .collect();
    let mut keep = keep.into_iter();
    gear.patches.retain(|_| keep.next().unwrap_or(true));
}
