//! The AV OFFICE device catalogue as StageBay library models (slice L, parity A4 to A13).
//!
//! `data/avoffice-catalog.json` holds the specs of the author's own AV OFFICE app, read with
//! `scripts/avoffice-library/extract.mjs` (ids, names, rack heights, ports, slots, cards,
//! lenses, LED tile facts; no drawing positions, images or code). Every figure is a snapshot
//! of the catalogue, not a datasheet: each model's `source` says so.
//!
//! The catalogue types its ports with one word (SDI, BNC, HDMI, JACK, ...). Where the word
//! settles the cable family the port is `confirmed`; where only the label can tell (a BNC may
//! carry reference, timecode, MADI or analog video; a DIN or Sub-D may carry any control
//! signal) the family is a reading of the label and the port is marked "à confirmer".

use crate::{
    CardModel, Category, Connector, DeviceModel, Dir, Family, Lens, PortSpec, Slot,
};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

const DATA: &str = include_str!("../data/avoffice-catalog.json");

/// Source line stored on every catalogue model.
pub const SOURCE: &str = "AV OFFICE catalogue (author's own app, snapshot 2026-12, unverified)";

#[derive(Deserialize)]
struct Catalog {
    devices: Vec<RawDevice>,
    cards: Vec<RawCard>,
}

#[derive(Deserialize)]
struct RawPort {
    id: String,
    label: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    dir: String,
    #[serde(default)]
    slot: Option<String>,
    #[serde(default)]
    ip: bool,
}

#[derive(Deserialize)]
struct RawSlot {
    id: String,
    label: String,
    accepts: Vec<String>,
    #[serde(default)]
    default: String,
    #[serde(default)]
    only: Vec<String>,
    #[serde(default)]
    fam: Option<String>,
}

#[derive(Deserialize)]
struct RawLens {
    id: String,
    name: String,
    #[serde(default)]
    note: String,
}

#[derive(Deserialize)]
struct RawDevice {
    id: String,
    brand: String,
    name: String,
    model: String,
    category: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    rack_units: u8,
    #[serde(default)]
    weight_kg: Option<f64>,
    #[serde(default)]
    rack_width: Option<String>,
    #[serde(default)]
    lenses: Vec<RawLens>,
    #[serde(default)]
    slots: Vec<RawSlot>,
    ports: Vec<RawPort>,
}

#[derive(Deserialize)]
struct RawCardPort {
    id: String,
    label: String,
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Deserialize)]
struct RawCard {
    id: String,
    name: String,
    kind: String,
    fam: String,
    ports: Vec<RawCardPort>,
}

fn catalog() -> &'static Catalog {
    static C: OnceLock<Catalog> = OnceLock::new();
    C.get_or_init(|| serde_json::from_str(DATA).expect("avoffice-catalog.json is valid"))
}

/// Family, connector and whether the reading is certain, from the catalogue's port word and
/// the port label.
pub fn read_port(kind: &str, label: &str) -> (Family, Connector, bool) {
    let l = label.to_uppercase();
    let has = |w: &str| l.contains(w);
    match kind {
        "SDI" => (Family::Sdi, Connector::Bnc, true),
        "BNC" => {
            if has("MADI") || has("WORD") || l.starts_with("WO ") || has("SPDIF") {
                (Family::AudioDigital, Connector::Bnc, true)
            } else if has("LTC") || has("TIMECODE") {
                (Family::Timecode, Connector::Bnc, true)
            } else if has("REF") || has("GENLOCK") || has("BLACK") || has("TRI-LEVEL") {
                (Family::Sync, Connector::Bnc, true)
            } else if has("COMPOSITE")
                || has("ANALOG")
                || has("CVBS")
                || has("UNIVERSAL")
                || has("R-Y")
                || has("B-Y")
                || has("H/C")
                || has("RGB")
            {
                (Family::Analog, Connector::Bnc, true)
            } else {
                // A plain "OUT 3" or "IN 2": 12G-SDI in practice, but only the label says so.
                (Family::Sdi, Connector::Bnc, false)
            }
        }
        "HDMI" => (Family::Tmds, Connector::Hdmi, true),
        "DVI" => (Family::Tmds, Connector::Dvi, true),
        "DP" => (Family::DisplayPort, Connector::DisplayPort, true),
        "RJ45" => (Family::Ethernet, Connector::Rj45, true),
        "etherCON" => (Family::Ethernet, Connector::EtherCon, true),
        "FIBRE" => (Family::Fibre, Connector::Fibre, true),
        "SFP" => (Family::Fibre, Connector::Sfp, true),
        "opticalCON" => (Family::Fibre, Connector::OpticalCon, true),
        "USB" => (Family::Usb, Connector::Usb, true),
        "IEC" => (Family::Power, Connector::Iec, true),
        "POWERCON" => (Family::Power, Connector::PowerCon, true),
        "DC" => (Family::Power, Connector::Dc, true),
        "CAMLOCK" => (Family::Power, Connector::Camlock, true),
        "TL4" => (Family::Power, Connector::Tl4, true),
        "TL5" => (Family::Power, Connector::Tl5, true),
        "SOCAPEX" => (Family::Power, Connector::Socapex, true),
        "P530" => (Family::Power, Connector::P530, true),
        "TRUE1" => (Family::Power, Connector::True1, true),
        "UG" => (Family::Power, Connector::Ug, true),
        "4PIN" => (Family::LedData, Connector::FourPin, true),
        "XLR" => {
            if has("DMX") {
                (Family::Control, Connector::Xlr3, false)
            } else {
                (Family::AudioBalanced, Connector::Xlr3, true)
            }
        }
        "JACK" => {
            if has("SPDIF") {
                (Family::AudioDigital, Connector::Jack, true)
            } else {
                (Family::AudioBalanced, Connector::Jack, false)
            }
        }
        "PHOENIX" => {
            if has("AUDIO") {
                (Family::AudioBalanced, Connector::Phoenix, false)
            } else {
                (Family::Control, Connector::Phoenix, false)
            }
        }
        "DIN" => (Family::Control, Connector::Din, false),
        "SUBD" => (Family::Control, Connector::SubD, false),
        // An unknown word is never guessed into a family that would let a wrong link pass.
        _ => (Family::Control, Connector::Din, false),
    }
}

fn dir_of(d: &str) -> Dir {
    match d {
        "in" => Dir::In,
        "out" => Dir::Out,
        _ => Dir::Io,
    }
}

fn spec(id: &str, label: &str, dir: Dir, kind: &str, ip: bool) -> PortSpec {
    let (family, connector, confirmed) = read_port(kind, label);
    PortSpec {
        id: id.into(),
        label: label.into(),
        dir,
        family,
        connector,
        confirmed,
        note: if ip { "IP".into() } else { String::new() },
    }
}

fn tag_of(fam: &str, kind: &str) -> String {
    format!("{fam}:{kind}")
}

fn category(c: &str) -> Category {
    match c {
        "Générique" => Category::Generic,
        "Serveur média" => Category::MediaServer,
        "Processeur LED" => Category::LedProcessor,
        "INTEGRATION LED" => Category::LedIntegration,
        "Panneau LED" => Category::LedPanel,
        "Processeur image" => Category::Processor,
        "Contrôle" => Category::Control,
        "Matrice" => Category::Matrix,
        "Convertisseur" => Category::Converter,
        "Synchro" => Category::Sync,
        "Frame Sync" => Category::FrameSync,
        "Distribution" => Category::Distribution,
        "Audio" => Category::Audio,
        "Extender" => Category::Extender,
        "Réseau" => Category::Network,
        "Moniteur" | "TV" => Category::Display,
        "Écran de projection" => Category::Screen,
        "Projecteur" => Category::Projector,
        "KVM" => Category::Kvm,
        "Alimentation" => Category::Power,
        "Console éclairage" | "Processeur éclairage" => Category::Lighting,
        "Enregistreur" => Category::Recorder,
        "Caméra système" | "Caméra cinéma" | "Caméra PTZ" => Category::Camera,
        "CCU" | "Panneau RCP" | "Contrôleur PTZ" => Category::CameraControl,
        "Accessoire rack" => Category::RackAccessory,
        _ => Category::Generic,
    }
}

fn card_dir(kind: &str, label: &str) -> Dir {
    match kind {
        "in" => Dir::In,
        "out" | "mvr" => Dir::Out,
        "opt" => {
            let l = label.to_uppercase();
            if l.contains(" IN") || l.starts_with("IN") {
                Dir::In
            } else if l.contains("OUT") {
                Dir::Out
            } else {
                Dir::Io
            }
        }
        _ => Dir::Io,
    }
}

fn cards() -> &'static BTreeMap<&'static str, CardModel> {
    static M: OnceLock<BTreeMap<&'static str, CardModel>> = OnceLock::new();
    M.get_or_init(|| {
        catalog()
            .cards
            .iter()
            .map(|c| {
                (
                    c.id.as_str(),
                    CardModel {
                        id: c.id.clone(),
                        name: c.name.clone(),
                        tag: tag_of(&c.fam, &c.kind),
                        ports: c
                            .ports
                            .iter()
                            .map(|p| {
                                spec(&p.id, &p.label, card_dir(&c.kind, &p.label), &p.kind, false)
                            })
                            .collect(),
                    },
                )
            })
            .collect()
    })
}

fn model(d: &RawDevice) -> DeviceModel {
    let all_cards = cards();
    let mut used: BTreeSet<&str> = BTreeSet::new();
    let slots: Vec<Slot> = d
        .slots
        .iter()
        .map(|s| {
            let fam = s.fam.as_deref().unwrap_or("em");
            let accepts: Vec<String> = if s.only.is_empty() {
                s.accepts.iter().map(|k| tag_of(fam, k)).collect()
            } else {
                s.only.iter().map(|id| format!("id:{id}")).collect()
            };
            for (id, c) in all_cards {
                if accepts.contains(&c.tag) || accepts.contains(&format!("id:{id}")) {
                    used.insert(id);
                }
            }
            Slot {
                id: s.id.clone(),
                label: s.label.clone(),
                accepts,
                default_card: s.default.clone(),
            }
        })
        .collect();
    DeviceModel {
        id: d.id.clone(),
        manufacturer: if d.brand.is_empty() || d.brand == "\u{2014}" {
            "G\u{e9}n\u{e9}rique".into()
        } else {
            d.brand.clone()
        },
        name: d.name.clone(),
        category: category(&d.category),
        rack_units: (d.rack_units > 0).then_some(d.rack_units),
        // A port tied to a slot is a port of that slot's default card: it comes with the card.
        ports: d
            .ports
            .iter()
            .filter(|p| p.slot.is_none())
            .map(|p| spec(&p.id, &p.label, dir_of(&p.dir), &p.kind, p.ip))
            .collect(),
        slots,
        cards: used.iter().map(|id| all_cards[id].clone()).collect(),
        lenses: d
            .lenses
            .iter()
            .map(|l| Lens {
                id: l.id.clone(),
                name: l.name.clone(),
                note: l.note.clone(),
            })
            .collect(),
        source: SOURCE.into(),
        description: if d.model.is_empty() || d.description.starts_with(&d.model) {
            d.description.clone()
        } else if d.description.is_empty() {
            d.model.clone()
        } else {
            format!("{} \u{2014} {}", d.model, d.description)
        },
        weight_g: d.weight_kg.map(|k| (k * 1000.0).round() as u32),
        rack_parts: match d.rack_width.as_deref() {
            Some("half") => 2,
            Some("third") => 3,
            Some("quarter") => 4,
            Some("fifth") => 5,
            _ => 0,
        },
    }
}

/// Every catalogue model, in catalogue order (sorted by id).
pub fn models() -> Vec<DeviceModel> {
    catalog().devices.iter().map(model).collect()
}

/// Number of catalogue models without building them.
pub fn model_count() -> usize {
    catalog().devices.len()
}
