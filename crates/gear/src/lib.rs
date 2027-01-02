//! Equipment, modules and patching (System Designer, GearConnect-style).
//!
//! An [`Item`] (a console, stage box, processor, switch...) carries any number
//! of [`Module`]s (expansion cards, I/O blocks), and each module carries
//! [`Port`]s. A [`Patch`] joins an output port to an input port of the same
//! signal. Nothing here is invented equipment data: the user (or a later
//! catalog import) supplies items, and templates only generate numbered ports.
//! Messages are French, like the other core crates.

pub mod edid;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dir {
    In,
    Out,
    /// Bidirectional (network, AES50, Dante, USB...).
    Io,
}

impl Dir {
    pub fn code(self) -> &'static str {
        match self {
            Dir::In => "in",
            Dir::Out => "out",
            Dir::Io => "io",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Port {
    /// Unique inside its item, for example "A1" or "SDI-3".
    pub id: String,
    pub label: String,
    /// Signal type as typed by the user ("XLR analog", "SDI", "Dante"...).
    pub signal: String,
    pub dir: Dir,
    #[serde(default)]
    pub connector: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Module {
    pub id: String,
    pub name: String,
    pub ports: Vec<Port>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub mfr: String,
    #[serde(default)]
    pub model: String,
    /// Department or area ("Audio", "Video", "FOH"...). Free text.
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub ip: String,
    #[serde(default)]
    pub notes: String,
    /// Set when the item was placed from the device library (model, cards, lens).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library: Option<LibraryRef>,
    /// Electrical data typed by the user or taken from a datasheet. Never guessed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<PowerSpec>,
    /// Per-port notes (IP, resolution, rate), by port id. Free text typed by the user; an
    /// empty field means not stated, never a default.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub port_info: BTreeMap<String, PortInfo>,
    /// Matrix crosspoints (AV OFFICE parity A8): output port id to the input port id it
    /// carries. An output without an entry carries nothing (never a guessed input).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub routes: BTreeMap<String, String>,
    pub modules: Vec<Module>,
    /// Size, weight and rack height with their source (ADR-0021). `None` means not stated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub physical: Option<Physical>,
    /// Datasheet reference (file name or URL) the physical and power figures come from.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub datasheet: String,
    /// Serial, asset ID, firmware and picture of this unit (ADR-0021 amendment). `None` means
    /// not stated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<Identity>,
    /// Standards and protocols the device is stated to support (ADR-0021 amendment). Only what
    /// was stated is listed: a standard that is absent is *not stated*, never "not supported".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub standards: Vec<Standard>,
    /// EDID block as imported with what was read from it. `None` means none imported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edid: Option<edid::Edid>,
    /// Locked against changes by accident (AV OFFICE parity A2). Not a security boundary:
    /// anyone can unlock it, then change it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
}

/// Physical facts about a device. Every field is `None` until stated: never read as zero.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Physical {
    #[serde(default)]
    pub weight_g: Option<u32>,
    #[serde(default)]
    pub width_mm: Option<u32>,
    #[serde(default)]
    pub height_mm: Option<u32>,
    #[serde(default)]
    pub depth_mm: Option<u32>,
    /// Rack height in rack units (1U = 1).
    #[serde(default)]
    pub rack_u: Option<u16>,
    /// Free space the maker asks for at the front and at the rear, in mm. `None` = not stated.
    #[serde(default)]
    pub clearance_front_mm: Option<u32>,
    #[serde(default)]
    pub clearance_rear_mm: Option<u32>,
    /// How it mounts ("rack ears", "shelf", "truss clamp"...), free text typed or from a datasheet.
    #[serde(default)]
    pub mounting: String,
    /// Allowed orientation ("upright only", "any"...), free text.
    #[serde(default)]
    pub orientation: String,
    /// Cooling ("front to rear", "side", "passive"...), free text.
    #[serde(default)]
    pub cooling: String,
    /// Where the figures come from (datasheet, measurement, user).
    #[serde(default)]
    pub source: String,
}

/// Who this unit is. Every field is free text typed or imported; an empty one is not stated.
/// Nothing here is ever generated.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identity {
    #[serde(default)]
    pub serial: String,
    /// The owner's asset tag (inventory label).
    #[serde(default)]
    pub asset_id: String,
    #[serde(default)]
    pub firmware: String,
    /// File name or URL of a picture of the device. Reference only; the file is not stored here.
    #[serde(default)]
    pub image: String,
}

impl Identity {
    pub fn is_empty(&self) -> bool {
        self.serial.is_empty()
            && self.asset_id.is_empty()
            && self.firmware.is_empty()
            && self.image.is_empty()
    }
}

/// A standard or protocol a device is stated to support.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Standard {
    Hdcp,
    Dante,
    Ndi,
    Aes67,
    Sdi,
    Hdmi,
    DisplayPort,
    ArtNet,
    Sacn,
    Osc,
    Midi,
    Gpio,
    Timecode,
}

impl Standard {
    pub const ALL: [Standard; 13] = [
        Standard::Hdcp,
        Standard::Dante,
        Standard::Ndi,
        Standard::Aes67,
        Standard::Sdi,
        Standard::Hdmi,
        Standard::DisplayPort,
        Standard::ArtNet,
        Standard::Sacn,
        Standard::Osc,
        Standard::Midi,
        Standard::Gpio,
        Standard::Timecode,
    ];

    /// Stable lowercase code (as stored and typed).
    pub fn code(self) -> &'static str {
        match self {
            Standard::Hdcp => "hdcp",
            Standard::Dante => "dante",
            Standard::Ndi => "ndi",
            Standard::Aes67 => "aes67",
            Standard::Sdi => "sdi",
            Standard::Hdmi => "hdmi",
            Standard::DisplayPort => "displayport",
            Standard::ArtNet => "artnet",
            Standard::Sacn => "sacn",
            Standard::Osc => "osc",
            Standard::Midi => "midi",
            Standard::Gpio => "gpio",
            Standard::Timecode => "timecode",
        }
    }

    /// Standard of typed text, ignoring case, spaces and punctuation ("Art-Net" = `ArtNet`).
    /// Unknown text is `None`: it is never guessed.
    pub fn from_text(text: &str) -> Option<Standard> {
        let n = norm(text);
        Standard::ALL.into_iter().find(|s| s.code() == n)
    }
}

/// Normalized signal family of a port, read from the free text the user typed. `Other`
/// keeps text that is not recognised: it is never guessed into a family.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SignalKind {
    Hdmi,
    Sdi,
    DisplayPort,
    Ethernet,
    Dante,
    Ndi,
    AudioAnalog,
    AudioDigital,
    Dmx,
    Power,
    Other,
}

/// Normalized connector family, read from typed text. See [`SignalKind`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConnectorKind {
    Hdmi,
    Bnc,
    DisplayPort,
    Rj45,
    Xlr,
    Iec,
    Nema,
    Other,
}

fn norm(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Signal family of typed text, ignoring case, spaces and punctuation. Empty text is `None`.
pub fn signal_kind(text: &str) -> Option<SignalKind> {
    let n = norm(text);
    if n.is_empty() {
        return None;
    }
    Some(match n.as_str() {
        "hdmi" => SignalKind::Hdmi,
        "sdi" | "3gsdi" | "6gsdi" | "12gsdi" | "hdsdi" => SignalKind::Sdi,
        "displayport" | "dp" => SignalKind::DisplayPort,
        "ethernet" | "rj45" | "lan" => SignalKind::Ethernet,
        "dante" => SignalKind::Dante,
        "ndi" => SignalKind::Ndi,
        "xlranalog" | "analog" | "analogaudio" | "line" | "mic" => SignalKind::AudioAnalog,
        "aes" | "aesebu" | "aes3" | "adat" | "spdif" => SignalKind::AudioDigital,
        "dmx" | "dmx512" => SignalKind::Dmx,
        "alimentation" | "power" | "ac" => SignalKind::Power,
        _ => SignalKind::Other,
    })
}

/// Connector family of typed text, ignoring case, spaces and punctuation. Empty text is `None`.
pub fn connector_kind(text: &str) -> Option<ConnectorKind> {
    let n = norm(text);
    if n.is_empty() {
        return None;
    }
    Some(match n.as_str() {
        "hdmi" => ConnectorKind::Hdmi,
        "bnc" => ConnectorKind::Bnc,
        "displayport" | "dp" => ConnectorKind::DisplayPort,
        "rj45" | "ethercon" => ConnectorKind::Rj45,
        "xlr" | "xlr3" | "xlr5" => ConnectorKind::Xlr,
        "iec" | "c13" | "c14" => ConnectorKind::Iec,
        s if s.starts_with("nema") => ConnectorKind::Nema,
        _ => ConnectorKind::Other,
    })
}

impl Port {
    pub fn signal_kind(&self) -> Option<SignalKind> {
        signal_kind(&self.signal)
    }
    pub fn connector_kind(&self) -> Option<ConnectorKind> {
        connector_kind(&self.connector)
    }
}

/// What the user states about one port (AV OFFICE parity A11): its IP address, the picture
/// resolution it carries, and the rate (refresh, or reference frequency on a sync port).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortInfo {
    #[serde(default)]
    pub ip: String,
    #[serde(default)]
    pub resolution: String,
    #[serde(default)]
    pub rate: String,
    #[serde(default)]
    pub note: String,
}

impl PortInfo {
    pub fn is_empty(&self) -> bool {
        self.ip.is_empty()
            && self.resolution.is_empty()
            && self.rate.is_empty()
            && self.note.is_empty()
    }
}

/// Power the device draws and, for a distro, UPS or generator, what it can supply.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PowerSpec {
    /// Power drawn, in watts. `None` means not known: it is never read as zero.
    #[serde(default)]
    pub draw_w: Option<u32>,
    /// Power the device can supply to downstream devices, in watts.
    #[serde(default)]
    pub capacity_w: Option<u32>,
    /// Where the figures come from (datasheet, nameplate, measurement).
    #[serde(default)]
    pub source: String,
}

/// Which library model an item was placed from, with its chosen cards and lens.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryRef {
    pub model: String,
    /// slot id to card id.
    #[serde(default)]
    pub cards: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub lens: Option<String>,
}

/// One side of a patch.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct End {
    pub item: String,
    pub port: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Patch {
    pub from: End,
    pub to: End,
    /// Optional cable id of the takeoff, so the patch list joins the cable list.
    #[serde(default)]
    pub cable: String,
    /// Adapter the gear list must carry for this patch (empty when none).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub adapter: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gear {
    pub items: Vec<Item>,
    pub patches: Vec<Patch>,
    /// Hand-placed device positions of the patch diagrams: diagram name, then item id, then
    /// the top-left corner in diagram units. A device without an entry keeps the automatic
    /// layout. Presentation only: it never changes a patch.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub diagram_pos: BTreeMap<String, BTreeMap<String, (i32, i32)>>,
}

/// Row of the patch list report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub from_item: String,
    pub from_module: String,
    pub from_port: String,
    pub to_item: String,
    pub to_module: String,
    pub to_port: String,
    pub signal: String,
    pub cable: String,
}

impl Item {
    pub fn ports(&self) -> impl Iterator<Item = (&Module, &Port)> {
        self.modules
            .iter()
            .flat_map(|m| m.ports.iter().map(move |p| (m, p)))
    }
    pub fn port(&self, id: &str) -> Option<(&Module, &Port)> {
        self.ports().find(|(_, p)| p.id == id)
    }
}

/// `count` numbered ports `PREFIX1..PREFIXn` of one signal and direction. This
/// is the only "template": it fills in numbers, never equipment facts.
pub fn numbered_ports(
    prefix: &str,
    count: u32,
    signal: &str,
    dir: Dir,
    connector: &str,
) -> Result<Vec<Port>, String> {
    let prefix = prefix.trim();
    if prefix.is_empty() || prefix.contains(char::is_whitespace) {
        return Err("Pr\u{e9}fixe de port requis, sans espace (par exemple IN).".into());
    }
    if count == 0 || count > 256 {
        return Err("Nombre de ports : 1 \u{e0} 256.".into());
    }
    if signal.trim().is_empty() {
        return Err("Type de signal requis.".into());
    }
    Ok((1..=count)
        .map(|n| Port {
            id: format!("{prefix}{n}"),
            label: format!("{prefix} {n}"),
            signal: signal.trim().into(),
            dir,
            connector: connector.trim().into(),
        })
        .collect())
}

impl Gear {
    pub fn item(&self, id: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.id == id)
    }

    pub fn add_item(&mut self, id: &str, name: &str) -> Result<(), String> {
        let id = id.trim();
        if id.is_empty() {
            return Err("Identifiant d\u{2019}appareil requis.".into());
        }
        if self.item(id).is_some() {
            return Err(format!(
                "L\u{2019}appareil \u{ab}\u{a0}{id}\u{a0}\u{bb} existe d\u{e9}j\u{e0}."
            ));
        }
        let name = name.trim();
        self.items.push(Item {
            id: id.into(),
            name: if name.is_empty() {
                id.into()
            } else {
                name.into()
            },
            ..Item::default()
        });
        Ok(())
    }

    pub fn set_locked(&mut self, id: &str, locked: bool) -> Result<(), String> {
        let item = self.items.iter_mut().find(|i| i.id == id);
        item.ok_or("Appareil introuvable.")?.locked = locked;
        Ok(())
    }

    /// Lock or unlock every device of an area (`Item::group`). Returns how many.
    pub fn set_area_locked(&mut self, area: &str, locked: bool) -> usize {
        let area = area.trim();
        let mut n = 0;
        for i in &mut self.items {
            if !area.is_empty() && i.group.trim() == area {
                i.locked = locked;
                n += 1;
            }
        }
        n
    }

    /// Refuse a change from `before` to `after` that alters a device locked in `before`,
    /// removes it, or changes the patches on it. Unlocking alone is allowed. Diagram
    /// positions are presentation and stay free.
    pub fn check_locks(before: &Gear, after: &Gear) -> Result<(), String> {
        fn on<'a>(g: &'a Gear, id: &'a str) -> impl Iterator<Item = &'a Patch> {
            g.patches
                .iter()
                .filter(move |p| p.from.item == id || p.to.item == id)
        }
        for old in before.items.iter().filter(|i| i.locked) {
            let same = after.item(&old.id).is_some_and(|new| {
                let unlocked_only = !new.locked && {
                    let mut back = new.clone();
                    back.locked = true;
                    back == *old
                };
                unlocked_only || new == old
            });
            if !same || !on(before, &old.id).eq(on(after, &old.id)) {
                return Err(format!(
                    "\u{ab}\u{a0}{}\u{a0}\u{bb} est verrouill\u{e9}. D\u{e9}verrouillez-le d\u{2019}abord.",
                    old.name
                ));
            }
        }
        Ok(())
    }

    /// Remove an item and every patch that touches it.
    pub fn remove_item(&mut self, id: &str) {
        self.items.retain(|i| i.id != id);
        self.patches
            .retain(|p| p.from.item != id && p.to.item != id);
        for m in self.diagram_pos.values_mut() {
            m.remove(id);
        }
        self.diagram_pos.retain(|_, m| !m.is_empty());
    }

    /// Pin `item` at (`x`, `y`) in diagram `diagram`. Negative coordinates are refused.
    pub fn set_diagram_pos(
        &mut self,
        diagram: &str,
        item: &str,
        x: i32,
        y: i32,
    ) -> Result<(), String> {
        if self.item(item).is_none() {
            return Err("Appareil introuvable.".into());
        }
        if x < 0 || y < 0 {
            return Err("Position hors du sch\u{e9}ma.".into());
        }
        self.diagram_pos
            .entry(diagram.into())
            .or_default()
            .insert(item.into(), (x, y));
        Ok(())
    }

    /// Move `item` to (`x`, `y`) and every other item of the same non-empty group by the same
    /// shift (AV OFFICE parity A10). `current` holds where each device is drawn now (pinned or
    /// automatic); a member missing from it, or one that would leave the diagram, is kept
    /// where it is and the whole move is refused, so a group never comes apart.
    pub fn move_group(
        &mut self,
        diagram: &str,
        item: &str,
        x: i32,
        y: i32,
        current: &BTreeMap<String, (i32, i32)>,
    ) -> Result<usize, String> {
        let group = self
            .item(item)
            .ok_or("Appareil introuvable.")?
            .group
            .trim()
            .to_string();
        let from = *current
            .get(item)
            .ok_or("Position de l\u{2019}appareil inconnue.")?;
        let (dx, dy) = (x - from.0, y - from.1);
        let members: Vec<String> = self
            .items
            .iter()
            .filter(|i| i.id != item && !group.is_empty() && i.group.trim() == group)
            .filter(|i| current.contains_key(&i.id))
            .map(|i| i.id.clone())
            .collect();
        let mut targets = vec![(item.to_string(), (x, y))];
        for m in &members {
            let p = current[m];
            targets.push((m.clone(), (p.0 + dx, p.1 + dy)));
        }
        if targets.iter().any(|(_, (tx, ty))| *tx < 0 || *ty < 0) {
            return Err("Le groupe sortirait du sch\u{e9}ma.".into());
        }
        for (id, (tx, ty)) in &targets {
            self.set_diagram_pos(diagram, id, *tx, *ty)?;
        }
        Ok(targets.len())
    }

    /// Back to the automatic layout for one diagram.
    pub fn clear_diagram_pos(&mut self, diagram: &str) {
        self.diagram_pos.remove(diagram);
    }

    /// Add a module with its ports. Port ids stay unique inside the item.
    pub fn add_module(&mut self, item: &str, name: &str, ports: Vec<Port>) -> Result<(), String> {
        let it = self
            .items
            .iter_mut()
            .find(|i| i.id == item)
            .ok_or("Appareil introuvable.")?;
        let name = name.trim();
        if name.is_empty() {
            return Err("Nom du module requis.".into());
        }
        let used: BTreeSet<&str> = it.ports().map(|(_, p)| p.id.as_str()).collect();
        if let Some(p) = ports.iter().find(|p| used.contains(p.id.as_str())) {
            return Err(format!(
                "Le port \u{ab}\u{a0}{}\u{a0}\u{bb} existe d\u{e9}j\u{e0} sur cet appareil (changez le pr\u{e9}fixe).",
                p.id
            ));
        }
        let mut next = it.modules.len() + 1;
        while it.modules.iter().any(|m| m.id == format!("M{next}")) {
            next += 1;
        }
        it.modules.push(Module {
            id: format!("M{next}"),
            name: name.into(),
            ports,
        });
        Ok(())
    }

    fn item_mut(&mut self, item: &str) -> Result<&mut Item, String> {
        self.items
            .iter_mut()
            .find(|i| i.id == item)
            .ok_or_else(|| format!("Appareil \u{ab}\u{a0}{item}\u{a0}\u{bb} inconnu."))
    }

    /// Set serial, asset ID, firmware and picture of `item`. Values are trimmed; an all-empty
    /// record clears the field. Refused when the item does not exist or another item already
    /// carries the same non-empty serial or asset ID (two units cannot share one).
    pub fn set_identity(&mut self, item: &str, mut id: Identity) -> Result<(), String> {
        for f in [
            &mut id.serial,
            &mut id.asset_id,
            &mut id.firmware,
            &mut id.image,
        ] {
            *f = f.trim().to_string();
        }
        self.item_mut(item)?;
        for (label, mine, of) in [
            ("Num\u{e9}ro de s\u{e9}rie", &id.serial, 0),
            ("Asset ID", &id.asset_id, 1),
        ] {
            if mine.is_empty() {
                continue;
            }
            let clash = self.items.iter().find(|o| {
                o.id != item
                    && o.identity.as_ref().is_some_and(|x| {
                        let v = if of == 0 { &x.serial } else { &x.asset_id };
                        v.eq_ignore_ascii_case(mine)
                    })
            });
            if let Some(o) = clash {
                return Err(format!(
                    "{label} \u{ab}\u{a0}{mine}\u{a0}\u{bb} d\u{e9}j\u{e0} utilis\u{e9} par {}.",
                    o.id
                ));
            }
        }
        self.item_mut(item)?.identity = if id.is_empty() { None } else { Some(id) };
        Ok(())
    }

    /// Set the physical facts of `item`. A stated number must be above zero (zero is not a
    /// size: leave the field empty instead). Text is trimmed. An all-empty record clears it.
    pub fn set_physical(&mut self, item: &str, mut p: Physical) -> Result<(), String> {
        for (label, v) in [
            ("Poids", p.weight_g),
            ("Largeur", p.width_mm),
            ("Hauteur", p.height_mm),
            ("Profondeur", p.depth_mm),
        ] {
            if v == Some(0) {
                return Err(format!(
                    "{label} : 0 n\u{2019}est pas une valeur, laissez vide."
                ));
            }
        }
        if p.rack_u == Some(0) {
            return Err("Hauteur en U : 0 n\u{2019}est pas une valeur, laissez vide.".into());
        }
        for f in [
            &mut p.source,
            &mut p.mounting,
            &mut p.orientation,
            &mut p.cooling,
        ] {
            *f = f.trim().to_string();
        }
        let it = self.item_mut(item)?;
        it.physical = if p == Physical::default() {
            None
        } else {
            Some(p)
        };
        Ok(())
    }

    /// Keep an imported EDID on `item` (`None` removes it). The block is already validated by
    /// [`edid::parse`]; this only stores it.
    pub fn set_edid(&mut self, item: &str, e: Option<edid::Edid>) -> Result<(), String> {
        self.item_mut(item)?.edid = e;
        Ok(())
    }

    /// Set the standards `item` is stated to support. Sorted and de-duplicated.
    pub fn set_standards(&mut self, item: &str, mut list: Vec<Standard>) -> Result<(), String> {
        list.sort();
        list.dedup();
        self.item_mut(item)?.standards = list;
        Ok(())
    }

    /// Set the per-port information of `port` on `item`. Values are trimmed; an all-empty
    /// record is removed. Refused when the item or the port does not exist.
    pub fn set_port_info(
        &mut self,
        item: &str,
        port: &str,
        mut info: PortInfo,
    ) -> Result<(), String> {
        let it = self
            .items
            .iter_mut()
            .find(|i| i.id == item)
            .ok_or_else(|| format!("Appareil \u{ab}\u{a0}{item}\u{a0}\u{bb} inconnu."))?;
        if it.port(port).is_none() {
            return Err(format!(
                "Port \u{ab}\u{a0}{port}\u{a0}\u{bb} inconnu sur {item}."
            ));
        }
        for f in [
            &mut info.ip,
            &mut info.resolution,
            &mut info.rate,
            &mut info.note,
        ] {
            *f = f.trim().to_string();
        }
        if info.is_empty() {
            it.port_info.remove(port);
        } else {
            it.port_info.insert(port.to_string(), info);
        }
        Ok(())
    }

    /// Route `input` to `output` on a matrix item. An empty `input` clears the crosspoint.
    /// Refused when the item or ports do not exist or the directions are wrong.
    pub fn set_route(&mut self, item: &str, output: &str, input: &str) -> Result<(), String> {
        let it = self
            .items
            .iter_mut()
            .find(|i| i.id == item)
            .ok_or_else(|| format!("Appareil \u{ab}\u{a0}{item}\u{a0}\u{bb} inconnu."))?;
        match it.port(output) {
            Some((_, p)) if p.dir != Dir::In => {}
            Some(_) => {
                return Err(format!(
                    "Le port \u{ab}\u{a0}{output}\u{a0}\u{bb} est une entr\u{e9}e."
                ));
            }
            None => {
                return Err(format!(
                    "Port \u{ab}\u{a0}{output}\u{a0}\u{bb} inconnu sur {item}."
                ));
            }
        }
        if input.is_empty() {
            it.routes.remove(output);
            return Ok(());
        }
        match it.port(input) {
            Some((_, p)) if p.dir != Dir::Out => {}
            Some(_) => {
                return Err(format!(
                    "Le port \u{ab}\u{a0}{input}\u{a0}\u{bb} est une sortie."
                ));
            }
            None => {
                return Err(format!(
                    "Port \u{ab}\u{a0}{input}\u{a0}\u{bb} inconnu sur {item}."
                ));
            }
        }
        it.routes.insert(output.to_string(), input.to_string());
        Ok(())
    }

    /// The resolution an output carries: what was stated for the routed input, or else for the
    /// output patched into that input, followed through further matrices. `None` when nothing
    /// along the way states one (never a default). A loop of routes ends in `None`.
    pub fn resolution_at(&self, item: &str, port: &str) -> Option<String> {
        self.resolution_walk(item, port, 0)
    }

    fn resolution_walk(&self, item: &str, port: &str, depth: usize) -> Option<String> {
        if depth > 16 {
            return None;
        }
        let it = self.item(item)?;
        if let Some(r) = it
            .port_info
            .get(port)
            .map(|i| i.resolution.as_str())
            .filter(|r| !r.is_empty())
        {
            return Some(r.to_string());
        }
        let (_, p) = it.port(port)?;
        if p.dir == Dir::In {
            // Follow the cable that feeds this input.
            let src = self
                .patches
                .iter()
                .find(|x| x.to.item == item && x.to.port == port)?;
            return self.resolution_walk(&src.from.item, &src.from.port, depth + 1);
        }
        // An output: follow its crosspoint to the input it carries.
        let input = it.routes.get(port)?;
        self.resolution_walk(item, input, depth + 1)
    }

    /// Remove a module and the patches on its ports.
    pub fn remove_module(&mut self, item: &str, module: &str) {
        let Some(it) = self.items.iter_mut().find(|i| i.id == item) else {
            return;
        };
        let gone: BTreeSet<String> = it
            .modules
            .iter()
            .filter(|m| m.id == module)
            .flat_map(|m| m.ports.iter().map(|p| p.id.clone()))
            .collect();
        it.modules.retain(|m| m.id != module);
        it.port_info.retain(|k, _| !gone.contains(k));
        it.routes
            .retain(|o, i| !gone.contains(o) && !gone.contains(i));
        self.patches.retain(|p| {
            !(p.from.item == item && gone.contains(&p.from.port)
                || p.to.item == item && gone.contains(&p.to.port))
        });
    }

    fn port_of(&self, e: &End) -> Option<&Port> {
        self.item(&e.item)?.port(&e.port).map(|(_, p)| p)
    }

    /// Why a patch cannot be made, or `Ok` with nothing changed. An output may
    /// feed several inputs; an input takes exactly one source.
    pub fn check_patch(&self, from: &End, to: &End) -> Result<(), String> {
        let a = self
            .port_of(from)
            .ok_or("Port de d\u{e9}part introuvable.")?;
        let b = self
            .port_of(to)
            .ok_or("Port d\u{2019}arriv\u{e9}e introuvable.")?;
        if from == to {
            return Err("Un port ne peut pas \u{ea}tre patch\u{e9} sur lui-m\u{ea}me.".into());
        }
        if a.dir == Dir::In {
            return Err(
                "Le d\u{e9}part doit \u{ea}tre une sortie (ou un port bidirectionnel).".into(),
            );
        }
        if b.dir == Dir::Out {
            return Err(
                "L\u{2019}arriv\u{e9}e doit \u{ea}tre une entr\u{e9}e (ou un port bidirectionnel)."
                    .into(),
            );
        }
        if !a.signal.eq_ignore_ascii_case(&b.signal) {
            return Err(format!(
                "Signaux diff\u{e9}rents : {} \u{2192} {}.",
                a.signal, b.signal
            ));
        }
        // An input takes one source; a bidirectional port is busy if patched either way.
        let dest_busy = self
            .patches
            .iter()
            .any(|p| p.to == *to || (b.dir == Dir::Io && p.from == *to));
        let src_busy = a.dir == Dir::Io && self.patches.iter().any(|p| p.to == *from);
        if dest_busy || src_busy {
            return Err("Ce port est d\u{e9}j\u{e0} patch\u{e9}.".into());
        }
        Ok(())
    }

    pub fn add_patch(&mut self, from: End, to: End, cable: &str) -> Result<(), String> {
        self.check_patch(&from, &to)?;
        self.patches.push(Patch {
            from,
            to,
            cable: cable.trim().into(),
            adapter: String::new(),
        });
        Ok(())
    }

    pub fn remove_patch(&mut self, at: usize) {
        if at < self.patches.len() {
            self.patches.remove(at);
        }
    }

    /// GearConnect-style bulk patch: join the free ports of module `a` of item
    /// `from` to the free compatible ports of module `b` of item `to`, in order.
    /// Returns how many patches were made. Ports that do not match stay free.
    pub fn bulk_patch(&mut self, from: (&str, &str), to: (&str, &str)) -> Result<usize, String> {
        let list = |g: &Gear, (item, module): (&str, &str)| -> Result<Vec<Port>, String> {
            let m = g
                .item(item)
                .and_then(|i| i.modules.iter().find(|m| m.id == module))
                .ok_or("Module introuvable.")?;
            Ok(m.ports.clone())
        };
        let src = list(self, from)?;
        let dst = list(self, to)?;
        let mut made = 0;
        let mut di = dst.iter();
        for s in &src {
            let a = End {
                item: from.0.into(),
                port: s.id.clone(),
            };
            if s.dir == Dir::In {
                continue;
            }
            for d in di.by_ref() {
                let b = End {
                    item: to.0.into(),
                    port: d.id.clone(),
                };
                if self.check_patch(&a, &b).is_ok() {
                    self.patches.push(Patch {
                        from: a.clone(),
                        to: b,
                        cable: String::new(),
                        adapter: String::new(),
                    });
                    made += 1;
                    break;
                }
            }
        }
        if made == 0 {
            return Err("Aucun port compatible \u{e0} patcher entre ces deux modules.".into());
        }
        Ok(made)
    }

    /// Patch list in the order the patches were made.
    pub fn patch_list(&self) -> Vec<Row> {
        self.patches
            .iter()
            .filter_map(|p| {
                let fi = self.item(&p.from.item)?;
                let ti = self.item(&p.to.item)?;
                let (fm, fp) = fi.port(&p.from.port)?;
                let (tm, tp) = ti.port(&p.to.port)?;
                Some(Row {
                    from_item: fi.name.clone(),
                    from_module: fm.name.clone(),
                    from_port: fp.label.clone(),
                    to_item: ti.name.clone(),
                    to_module: tm.name.clone(),
                    to_port: tp.label.clone(),
                    signal: fp.signal.clone(),
                    cable: p.cable.clone(),
                })
            })
            .collect()
    }

    /// Ports that nothing is patched to or from.
    pub fn unpatched(&self) -> Vec<(String, String)> {
        let used: BTreeSet<&End> = self.patches.iter().flat_map(|p| [&p.from, &p.to]).collect();
        self.items
            .iter()
            .flat_map(|i| {
                i.ports()
                    .filter(|(_, p)| {
                        !used.contains(&End {
                            item: i.id.clone(),
                            port: p.id.clone(),
                        })
                    })
                    .map(|(_, p)| (i.name.clone(), p.label.clone()))
                    .collect::<Vec<_>>()
            })
            .collect()
    }
}

fn csv_cell(s: &str) -> String {
    // Quote when needed and neutralise spreadsheet formulas in imported text.
    let mut t = s.replace('"', "\"\"");
    if t.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        t.insert(0, '\'');
    }
    if t.contains([',', '"', '\n', '\r']) || t != s {
        format!("\"{t}\"")
    } else {
        t
    }
}

/// The patch list as CSV (header included), UTF-8, `\n` line ends.
pub fn patch_list_csv(rows: &[Row]) -> String {
    let mut out =
        String::from("From item,From module,From port,To item,To module,To port,Signal,Cable\n");
    for r in rows {
        let cells = [
            &r.from_item,
            &r.from_module,
            &r.from_port,
            &r.to_item,
            &r.to_module,
            &r.to_port,
            &r.signal,
            &r.cable,
        ];
        out.push_str(
            &cells
                .iter()
                .map(|c| csv_cell(c))
                .collect::<Vec<_>>()
                .join(","),
        );
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod kind_tests {
    use super::*;

    #[test]
    fn kinds_ignore_case_space_and_punctuation() {
        assert_eq!(signal_kind(" hdmi "), Some(SignalKind::Hdmi));
        assert_eq!(signal_kind("HDMI"), Some(SignalKind::Hdmi));
        assert_eq!(signal_kind("12G-SDI"), Some(SignalKind::Sdi));
        assert_eq!(signal_kind("XLR analog"), Some(SignalKind::AudioAnalog));
        assert_eq!(connector_kind("NEMA 5-15"), Some(ConnectorKind::Nema));
        assert_eq!(connector_kind("RJ-45"), Some(ConnectorKind::Rj45));
    }

    #[test]
    fn empty_is_none_and_unknown_is_other_never_guessed() {
        assert_eq!(signal_kind("  "), None);
        assert_eq!(connector_kind(""), None);
        assert_eq!(signal_kind("Flux capacitor"), Some(SignalKind::Other));
        assert_eq!(connector_kind("Speakon"), Some(ConnectorKind::Other));
    }

    #[test]
    fn old_item_json_without_new_fields_still_loads() {
        let it: Item = serde_json::from_str(r#"{"id":"a","name":"A","modules":[]}"#).unwrap();
        assert!(it.physical.is_none() && it.datasheet.is_empty());
        let back = serde_json::to_string(&it).unwrap();
        assert!(!back.contains("physical") && !back.contains("datasheet"));
    }

    #[test]
    fn unstated_physical_is_none_not_zero() {
        let p = Physical::default();
        assert_eq!(p.weight_g, None);
        assert_eq!(p.rack_u, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rig() -> Gear {
        let mut g = Gear::default();
        g.add_item("STAGEBOX", "Stage box").unwrap();
        g.add_item("CONSOLE", "Console").unwrap();
        let outs = numbered_ports("OUT", 4, "XLR analog", Dir::Out, "XLR").unwrap();
        g.add_module("STAGEBOX", "Output card", outs).unwrap();
        let ins = numbered_ports("IN", 4, "xlr ANALOG", Dir::In, "XLR").unwrap();
        g.add_module("CONSOLE", "Input card", ins).unwrap();
        g
    }

    fn end(i: &str, p: &str) -> End {
        End {
            item: i.into(),
            port: p.into(),
        }
    }

    #[test]
    fn numbered_ports_are_validated() {
        assert_eq!(numbered_ports("A", 3, "SDI", Dir::In, "").unwrap().len(), 3);
        assert!(numbered_ports("", 3, "SDI", Dir::In, "").is_err());
        assert!(numbered_ports("A B", 3, "SDI", Dir::In, "").is_err());
        assert!(numbered_ports("A", 0, "SDI", Dir::In, "").is_err());
        assert!(numbered_ports("A", 3, " ", Dir::In, "").is_err());
    }

    #[test]
    fn items_and_modules_are_unique() {
        let mut g = rig();
        assert!(g.add_item("STAGEBOX", "x").is_err());
        assert!(g.add_item(" ", "x").is_err());
        let again = numbered_ports("OUT", 2, "XLR analog", Dir::Out, "").unwrap();
        assert!(g.add_module("STAGEBOX", "Dup", again).is_err());
        assert!(g.add_module("NOPE", "m", vec![]).is_err());
        assert_eq!(g.item("STAGEBOX").unwrap().modules[0].id, "M1");
    }

    #[test]
    fn patch_rules() {
        let mut g = rig();
        g.add_patch(end("STAGEBOX", "OUT1"), end("CONSOLE", "IN1"), "C-001")
            .unwrap();
        // input already fed
        assert!(
            g.add_patch(end("STAGEBOX", "OUT2"), end("CONSOLE", "IN1"), "")
                .is_err()
        );
        // wrong direction
        assert!(
            g.check_patch(&end("CONSOLE", "IN2"), &end("STAGEBOX", "OUT2"))
                .is_err()
        );
        // unknown port, same port
        assert!(
            g.check_patch(&end("CONSOLE", "ZZ"), &end("STAGEBOX", "OUT2"))
                .is_err()
        );
        assert!(
            g.check_patch(&end("STAGEBOX", "OUT1"), &end("STAGEBOX", "OUT1"))
                .is_err()
        );
        // one output may feed two inputs
        g.add_patch(end("STAGEBOX", "OUT1"), end("CONSOLE", "IN2"), "")
            .unwrap();
        assert_eq!(g.patches.len(), 2);
    }

    #[test]
    fn different_signals_are_refused() {
        let mut g = rig();
        g.add_item("TV", "Monitor").unwrap();
        let hd = numbered_ports("HDMI", 1, "HDMI", Dir::In, "HDMI").unwrap();
        g.add_module("TV", "Inputs", hd).unwrap();
        let e = g
            .check_patch(&end("STAGEBOX", "OUT1"), &end("TV", "HDMI1"))
            .unwrap_err();
        assert!(e.contains("Signaux diff"), "{e}");
    }

    #[test]
    fn bulk_patch_joins_in_order_and_skips_used_ports() {
        let mut g = rig();
        g.add_patch(end("STAGEBOX", "OUT1"), end("CONSOLE", "IN1"), "")
            .unwrap();
        let n = g.bulk_patch(("STAGEBOX", "M1"), ("CONSOLE", "M1")).unwrap();
        // OUT1 -> IN1 is taken, so OUT1 goes to IN2, OUT2 to IN3, OUT3 to IN4, OUT4 has nothing left.
        assert_eq!(n, 3);
        assert_eq!(g.patches.len(), 4);
        assert!(g.bulk_patch(("STAGEBOX", "M1"), ("CONSOLE", "M1")).is_err());
        assert!(g.bulk_patch(("STAGEBOX", "M9"), ("CONSOLE", "M1")).is_err());
    }

    #[test]
    fn removing_module_or_item_drops_its_patches() {
        let mut g = rig();
        g.bulk_patch(("STAGEBOX", "M1"), ("CONSOLE", "M1")).unwrap();
        assert_eq!(g.patches.len(), 4);
        g.remove_module("CONSOLE", "M1");
        assert!(g.patches.is_empty());
        let mut g = rig();
        g.bulk_patch(("STAGEBOX", "M1"), ("CONSOLE", "M1")).unwrap();
        g.remove_item("STAGEBOX");
        assert!(g.patches.is_empty() && g.items.len() == 1);
    }

    #[test]
    fn patch_list_and_unpatched() {
        let mut g = rig();
        g.add_patch(end("STAGEBOX", "OUT2"), end("CONSOLE", "IN3"), "C-9")
            .unwrap();
        let rows = g.patch_list();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].from_item, "Stage box");
        assert_eq!(rows[0].to_port, "IN 3");
        assert_eq!(rows[0].cable, "C-9");
        assert_eq!(g.unpatched().len(), 8 - 2);
    }

    #[test]
    fn csv_quotes_and_neutralises_formulas() {
        let rows = vec![Row {
            from_item: "A, B".into(),
            from_module: "m".into(),
            from_port: "=SUM(1)".into(),
            to_item: "say \"hi\"".into(),
            to_module: "m".into(),
            to_port: "p".into(),
            signal: "XLR".into(),
            cable: String::new(),
        }];
        let c = patch_list_csv(&rows);
        let line = c.lines().nth(1).unwrap();
        assert!(line.starts_with("\"A, B\",m,\"'=SUM(1)\","), "{line}");
        assert!(line.contains("\"say \"\"hi\"\"\""), "{line}");
        assert!(c.starts_with("From item,"));
    }

    #[test]
    fn round_trips_as_json() {
        let g = rig();
        let j = serde_json::to_string(&g).unwrap();
        assert_eq!(serde_json::from_str::<Gear>(&j).unwrap(), g);
    }
}

#[cfg(test)]
mod diagram_pos_tests {
    use super::*;

    #[test]
    fn positions_are_checked_saved_and_follow_the_device() {
        let mut g = Gear::default();
        g.add_item("A", "A").unwrap();
        assert!(g.set_diagram_pos("VIDEO", "NOPE", 1, 1).is_err());
        assert!(g.set_diagram_pos("VIDEO", "A", -1, 0).is_err());
        g.set_diagram_pos("VIDEO", "A", 10, 20).unwrap();
        let j = serde_json::to_string(&g).unwrap();
        assert_eq!(serde_json::from_str::<Gear>(&j).unwrap(), g);
        // Old documents without the field still load, and an empty map is not written.
        let old: Gear = serde_json::from_str(r#"{"items":[],"patches":[]}"#).unwrap();
        assert!(!serde_json::to_string(&old).unwrap().contains("diagram_pos"));
        g.remove_item("A");
        assert!(g.diagram_pos.is_empty());
    }
}

#[cfg(test)]
mod lock_tests {
    use super::*;

    fn rig() -> Gear {
        let mut g = Gear::default();
        for (id, area) in [("foh", "FOH"), ("amp", "FOH"), ("cam", "Video")] {
            g.add_item(id, id).unwrap();
            g.items.last_mut().unwrap().group = area.into();
        }
        for (id, dir) in [("foh", Dir::Out), ("amp", Dir::In), ("cam", Dir::Out)] {
            g.add_module(id, "IO", numbered_ports("P", 2, "SDI", dir, "BNC").unwrap())
                .unwrap();
        }
        g
    }

    fn end(i: &str) -> End {
        End {
            item: i.into(),
            port: "P1".into(),
        }
    }

    #[test]
    fn an_area_locks_and_unlocks_all_its_devices_and_no_other() {
        let mut g = rig();
        assert_eq!(g.set_area_locked("FOH", true), 2);
        assert!(g.item("foh").unwrap().locked && g.item("amp").unwrap().locked);
        assert!(!g.item("cam").unwrap().locked);
        assert_eq!(g.set_area_locked("FOH", false), 2);
        assert!(!g.item("amp").unwrap().locked);
        assert_eq!(g.set_area_locked(" ", true), 0); // no area is not an area
    }

    #[test]
    fn a_locked_device_cannot_be_edited_removed_or_repatched() {
        let mut before = rig();
        before.add_patch(end("foh"), end("amp"), "").unwrap();
        before.set_locked("amp", true).unwrap();
        let refused = |f: &dyn Fn(&mut Gear)| {
            let mut after = before.clone();
            f(&mut after);
            Gear::check_locks(&before, &after).is_err()
        };
        assert!(refused(&|g| g.items[1].name = "x".into()));
        assert!(refused(&|g| g.remove_item("amp")));
        assert!(refused(&|g| g.remove_patch(0)));
        assert!(refused(&|g| g.remove_item("foh"))); // takes the patch with it
        assert!(refused(&|g| {
            let mut p = g.patches[0].clone();
            p.cable = "C-9".into();
            g.patches[0] = p;
        }));
        // unlocking and editing in one save is refused; unlocking alone is not
        assert!(refused(&|g| {
            g.set_locked("amp", false).unwrap();
            g.items[1].name = "x".into();
        }));
        assert!(!refused(&|g| g.set_locked("amp", false).unwrap()));
        // the rest of the equipment stays editable
        assert!(!refused(&|g| g.items[2].name = "x".into()));
        assert!(!refused(&|g| g.add_item("new", "new").unwrap()));
    }

    #[test]
    fn the_refusal_names_the_device_and_old_files_are_unlocked() {
        let mut before = rig();
        before.set_locked("cam", true).unwrap();
        let mut after = before.clone();
        after.remove_item("cam");
        assert!(
            Gear::check_locks(&before, &after)
                .unwrap_err()
                .contains("cam")
        );
        assert!(before.set_locked("nope", true).is_err());
        let old = r#"{"items":[{"id":"a","name":"a","modules":[]}],"patches":[]}"#;
        assert!(!serde_json::from_str::<Gear>(old).unwrap().items[0].locked);
    }
}
