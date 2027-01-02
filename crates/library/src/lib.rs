//! Video device library and diagram connection logic (slice L, ADR-0014).
//!
//! A [`DeviceModel`] lists typed ports, card slots and lenses. Port facts are
//! **data with a source reference**; a port the maker has not published is
//! marked `confirmed: false` ("to be confirmed") and never guessed. Nothing
//! here is copied from a vendor library: the built-in entries are generic
//! templates authored for StageBay, and [`avoffice`] adds the catalogue of the
//! author's own AV OFFICE app (specs only, with its source on every model).
//!
//! Connection rules are pure: an output feeds an input of the same cable
//! [`Family`]; a different connector inside the family needs an [`Adapter`]
//! (reported, so the caller can add it to the gear list); anything else is
//! refused with a reason. Messages are French, like the other core crates.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub mod avoffice;
pub mod builtin;
pub mod diagram;
pub mod gear_link;
pub mod layout;
pub mod overrides;
pub mod power;
pub mod svg;

/// Cable family: what must match from one end to the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Family {
    Sdi,
    /// HDMI and DVI-D share the same digital video link.
    Tmds,
    DisplayPort,
    Ethernet,
    FibreSingle,
    FibreMulti,
    /// Reference sync (genlock, tri-level, black burst) on coax.
    Sync,
    Timecode,
    AudioBalanced,
    Usb,
    Power,
    /// Fibre whose mode (single or multi) the catalogue does not give.
    Fibre,
    /// Analog video (composite, component, RGB).
    Analog,
    /// Digital audio on coax or fibre (MADI, word clock, S/PDIF).
    AudioDigital,
    /// Serial and DMX control (RS-422, DIN, GPI).
    Control,
    /// LED data to the processor chain (4-pin, node outputs).
    LedData,
}

impl Family {
    pub fn label(self) -> &'static str {
        match self {
            Family::Sdi => "SDI",
            Family::Tmds => "HDMI/DVI",
            Family::DisplayPort => "DisplayPort",
            Family::Ethernet => "Ethernet",
            Family::FibreSingle => "Fibre monomode",
            Family::FibreMulti => "Fibre multimode",
            Family::Sync => "Synchro",
            Family::Timecode => "Timecode",
            Family::AudioBalanced => "Audio sym\u{e9}trique",
            Family::Usb => "USB",
            Family::Power => "Alimentation",
            Family::Fibre => "Fibre",
            Family::Analog => "Vid\u{e9}o analogique",
            Family::AudioDigital => "Audio num\u{e9}rique",
            Family::Control => "Contr\u{f4}le",
            Family::LedData => "Donn\u{e9}es LED",
        }
    }

    pub const ALL: [Family; 16] = [
        Family::Sdi,
        Family::Tmds,
        Family::DisplayPort,
        Family::Ethernet,
        Family::FibreSingle,
        Family::FibreMulti,
        Family::Sync,
        Family::Timecode,
        Family::AudioBalanced,
        Family::Usb,
        Family::Power,
        Family::Fibre,
        Family::Analog,
        Family::AudioDigital,
        Family::Control,
        Family::LedData,
    ];

    pub fn from_label(s: &str) -> Option<Family> {
        Family::ALL.into_iter().find(|f| f.label() == s)
    }

    /// The sub-diagram this family is drawn in.
    pub fn diagram(self) -> Diagram {
        match self {
            Family::Sdi | Family::Tmds | Family::DisplayPort | Family::Analog | Family::LedData => {
                Diagram::Video
            }
            Family::Ethernet
            | Family::FibreSingle
            | Family::FibreMulti
            | Family::Fibre
            | Family::Control => Diagram::Network,
            Family::Sync => Diagram::Sync,
            Family::Timecode | Family::AudioBalanced | Family::AudioDigital => Diagram::Audio,
            Family::Usb => Diagram::Usb,
            Family::Power => Diagram::Power,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Diagram {
    /// Every wire of every family on one drawing. Not part of [`Diagram::ALL`].
    Master,
    Video,
    Network,
    Sync,
    Audio,
    Usb,
    Power,
}

impl Diagram {
    pub const ALL: [Diagram; 6] = [
        Diagram::Video,
        Diagram::Network,
        Diagram::Sync,
        Diagram::Audio,
        Diagram::Usb,
        Diagram::Power,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Diagram::Master => "MASTER",
            Diagram::Video => "VIDEO",
            Diagram::Network => "NETWORK",
            Diagram::Sync => "SYNCHRO",
            Diagram::Audio => "AUDIO/TIMECODE",
            Diagram::Usb => "USB",
            Diagram::Power => "POWER",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Connector {
    Bnc,
    Hdmi,
    MiniHdmi,
    Dvi,
    DisplayPort,
    FibreLc,
    FibreSc,
    Rj45,
    EtherCon,
    Xlr3,
    UsbA,
    UsbC,
    PowerCon,
    Iec,
    /// Generic USB: the catalogue does not say A, B or C.
    Usb,
    /// Generic fibre: the catalogue does not say the ferrule.
    Fibre,
    Sfp,
    OpticalCon,
    Jack,
    True1,
    FourPin,
    Din,
    Dc,
    SubD,
    Phoenix,
    Ug,
    Camlock,
    Tl4,
    Tl5,
    Socapex,
    P530,
    /// Loudspeaker connector (Neutrik speakON type).
    Speakon,
}

impl Connector {
    pub const ALL: [Connector; 32] = [
        Connector::Bnc,
        Connector::Hdmi,
        Connector::MiniHdmi,
        Connector::Dvi,
        Connector::DisplayPort,
        Connector::FibreLc,
        Connector::FibreSc,
        Connector::Rj45,
        Connector::EtherCon,
        Connector::Xlr3,
        Connector::UsbA,
        Connector::UsbC,
        Connector::PowerCon,
        Connector::Iec,
        Connector::Usb,
        Connector::Fibre,
        Connector::Sfp,
        Connector::OpticalCon,
        Connector::Jack,
        Connector::True1,
        Connector::FourPin,
        Connector::Din,
        Connector::Dc,
        Connector::SubD,
        Connector::Phoenix,
        Connector::Ug,
        Connector::Camlock,
        Connector::Tl4,
        Connector::Tl5,
        Connector::Socapex,
        Connector::P530,
        Connector::Speakon,
    ];

    pub fn from_label(s: &str) -> Option<Connector> {
        Connector::ALL.into_iter().find(|c| c.label() == s)
    }

    pub fn label(self) -> &'static str {
        match self {
            Connector::Bnc => "BNC",
            Connector::Hdmi => "HDMI",
            Connector::MiniHdmi => "Mini HDMI",
            Connector::Dvi => "DVI-D",
            Connector::DisplayPort => "DisplayPort",
            Connector::FibreLc => "Fibre LC",
            Connector::FibreSc => "Fibre SC",
            Connector::Rj45 => "RJ45",
            Connector::EtherCon => "etherCON",
            Connector::Xlr3 => "XLR 3",
            Connector::UsbA => "USB-A",
            Connector::UsbC => "USB-C",
            Connector::PowerCon => "powerCON",
            Connector::Iec => "IEC",
            Connector::Usb => "USB",
            Connector::Fibre => "Fibre",
            Connector::Sfp => "SFP",
            Connector::OpticalCon => "opticalCON",
            Connector::Jack => "Jack",
            Connector::True1 => "TRUE1",
            Connector::FourPin => "4 PIN",
            Connector::Din => "DIN",
            Connector::Dc => "DC",
            Connector::SubD => "Sub-D",
            Connector::Phoenix => "Phoenix",
            Connector::Ug => "UG",
            Connector::Camlock => "Camlock",
            Connector::Tl4 => "TL4",
            Connector::Tl5 => "TL5",
            Connector::Socapex => "Socapex",
            Connector::P530 => "P530",
            Connector::Speakon => "speakON",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dir {
    In,
    Out,
    Io,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortSpec {
    /// Unique inside the model (or the card), for example "SDI-IN1".
    pub id: String,
    pub label: String,
    pub dir: Dir,
    pub family: Family,
    pub connector: Connector,
    /// False when the maker has not published this port: shown "\u{e0} confirmer".
    pub confirmed: bool,
    #[serde(default)]
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Slot {
    pub id: String,
    pub label: String,
    /// Card tags this slot accepts. An entry `id:<card id>` accepts that one card.
    pub accepts: Vec<String>,
    /// Card the maker ships in this slot (empty: none). Used as the default configuration.
    #[serde(default)]
    pub default_card: String,
}

impl Slot {
    /// True when `card` fits this slot.
    pub fn accepts_card(&self, card: &CardModel) -> bool {
        self.accepts.contains(&card.tag) || self.accepts.contains(&format!("id:{}", card.id))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardModel {
    pub id: String,
    pub name: String,
    pub tag: String,
    pub ports: Vec<PortSpec>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lens {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Source,
    Camera,
    Switcher,
    Processor,
    MediaServer,
    Display,
    Projector,
    LedProcessor,
    Network,
    Converter,
    Recorder,
    Generic,
    LedIntegration,
    LedPanel,
    Control,
    Matrix,
    Sync,
    FrameSync,
    Distribution,
    Audio,
    Extender,
    Screen,
    Kvm,
    Power,
    Lighting,
    CameraControl,
    RackAccessory,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceModel {
    pub id: String,
    pub manufacturer: String,
    pub name: String,
    pub category: Category,
    /// Rack units; `None` for non-rack gear.
    pub rack_units: Option<u8>,
    pub ports: Vec<PortSpec>,
    pub slots: Vec<Slot>,
    pub cards: Vec<CardModel>,
    pub lenses: Vec<Lens>,
    /// Where the facts come from (manual, datasheet, "StageBay generic template").
    pub source: String,
    #[serde(default)]
    pub description: String,
    /// Weight in grams when the catalogue gives one.
    #[serde(default)]
    pub weight_g: Option<u32>,
    /// The rack width is split in this many equal slots and the device takes one (2 = half
    /// width). 0 or 1 means full width.
    #[serde(default)]
    pub rack_parts: u8,
}

/// The cards a model ships with, slot id to card id (empty slots left out).
pub fn default_config(model: &DeviceModel) -> Config {
    Config {
        cards: model
            .slots
            .iter()
            .filter(|s| !s.default_card.is_empty())
            .map(|s| (s.id.clone(), s.default_card.clone()))
            .collect(),
        lens: None,
    }
}

/// A device as placed in a project: model plus chosen cards and lens.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    /// slot id to card id.
    pub cards: BTreeMap<String, String>,
    pub lens: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedPort {
    /// "SDI-IN1" for fixed ports, "S1/SDI-IN1" for a port on the card in slot S1.
    pub id: String,
    pub spec: PortSpec,
}

/// All ports of a configured device, fixed ports first, then card ports by slot.
pub fn resolve(model: &DeviceModel, cfg: &Config) -> Result<Vec<ResolvedPort>, String> {
    let mut out: Vec<ResolvedPort> = model
        .ports
        .iter()
        .map(|p| ResolvedPort {
            id: p.id.clone(),
            spec: p.clone(),
        })
        .collect();
    for (slot_id, card_id) in &cfg.cards {
        let slot = model
            .slots
            .iter()
            .find(|s| &s.id == slot_id)
            .ok_or_else(|| format!("Emplacement \u{ab}\u{a0}{slot_id}\u{a0}\u{bb} inconnu."))?;
        let card = model
            .cards
            .iter()
            .find(|c| &c.id == card_id)
            .ok_or_else(|| format!("Carte \u{ab}\u{a0}{card_id}\u{a0}\u{bb} inconnue."))?;
        if !slot.accepts_card(card) {
            return Err(format!(
                "La carte \u{ab}\u{a0}{}\u{a0}\u{bb} ne va pas dans l\u{2019}emplacement {}.",
                card.name, slot.label
            ));
        }
        for p in &card.ports {
            out.push(ResolvedPort {
                id: format!("{slot_id}/{}", p.id),
                spec: p.clone(),
            });
        }
    }
    if let Some(l) = &cfg.lens
        && !model.lenses.iter().any(|x| &x.id == l)
    {
        return Err(format!(
            "Objectif \u{ab}\u{a0}{l}\u{a0}\u{bb} inconnu pour ce mod\u{e8}le."
        ));
    }
    Ok(out)
}

/// An adapter or converter the gear list must carry for a connection.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Adapter {
    pub name: String,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Connect {
    Direct,
    NeedsAdapter(Adapter),
    Refused(String),
}

/// Adapters inside a family, by connector pair (order-free for passive ones).
fn adapter_between(a: Connector, b: Connector, family: Family) -> Option<Adapter> {
    use Connector::*;
    let pair = |x, y| (a == x && b == y) || (a == y && b == x);
    let (name, note) = match family {
        Family::Tmds if pair(Hdmi, MiniHdmi) => ("Adaptateur HDMI / Mini HDMI", ""),
        Family::Tmds if pair(Hdmi, Dvi) => (
            "Adaptateur HDMI / DVI-D",
            "Vid\u{e9}o seule : le son HDMI n\u{2019}est pas transport\u{e9}.",
        ),
        Family::Tmds if pair(MiniHdmi, Dvi) => (
            "Adaptateur Mini HDMI / DVI-D",
            "Vid\u{e9}o seule : le son HDMI n\u{2019}est pas transport\u{e9}.",
        ),
        Family::FibreSingle | Family::FibreMulti | Family::Fibre if pair(FibreLc, FibreSc) => {
            ("Cordon ou adaptateur fibre LC / SC", "")
        }
        Family::Ethernet if pair(Rj45, EtherCon) => ("Adaptateur RJ45 / etherCON", ""),
        Family::Usb if pair(UsbA, UsbC) => ("Adaptateur USB-A / USB-C", ""),
        _ => return None,
    };
    Some(Adapter {
        name: name.into(),
        note: note.into(),
    })
}

/// Decide a connection from `from` to `to`.
pub fn connect(from: &PortSpec, to: &PortSpec) -> Connect {
    if from.dir == Dir::In {
        return Connect::Refused(
            "Le d\u{e9}part doit \u{ea}tre une sortie (ou un port bidirectionnel).".into(),
        );
    }
    if to.dir == Dir::Out {
        return Connect::Refused(
            "L\u{2019}arriv\u{e9}e doit \u{ea}tre une entr\u{e9}e (ou un port bidirectionnel)."
                .into(),
        );
    }
    if from.family != to.family {
        return Connect::Refused(format!(
            "Familles de c\u{e2}ble diff\u{e9}rentes : {} \u{2192} {} (un convertisseur est n\u{e9}cessaire).",
            from.family.label(),
            to.family.label()
        ));
    }
    if from.connector == to.connector {
        return Connect::Direct;
    }
    // The catalogue gives only "USB" or "Fibre" for many ports: the cable ends are the user's
    // choice, so a generic end never needs an adapter.
    let generic = |c: Connector| matches!(c, Connector::Usb | Connector::Fibre);
    if matches!(from.family, Family::Usb | Family::Fibre)
        && (generic(from.connector) || generic(to.connector))
    {
        return Connect::Direct;
    }
    match adapter_between(from.connector, to.connector, from.family) {
        Some(a) => Connect::NeedsAdapter(a),
        None => Connect::Refused(format!(
            "Pas d\u{2019}adaptateur connu entre {} et {}.",
            from.connector.label(),
            to.connector.label()
        )),
    }
}

#[cfg(test)]
mod tests;
