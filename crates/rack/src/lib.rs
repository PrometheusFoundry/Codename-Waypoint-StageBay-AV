//! Rack planner (AV OFFICE parity A17, A18, A21 data side; slice D of ADR-0014).
//!
//! A rack has a height in rack units (RU, 1 = bottom). A placement puts either an
//! equipment item (by id, from `cablepath_gear::Gear`, the single source of truth) or a
//! free accessory (blank panel, shelf, drawer) in a face of the rack, over a number of
//! RU, in one slot of an equal division of the rack width (full, half, third, quarter,
//! fifth). Nothing here invents a device height: the user states it.
//! Overlaps, out-of-range placements and unknown or duplicated devices are findings;
//! the planner refuses to create an overlap, and reports ones that arrive later (an
//! import, a deleted item). Messages are French, like the other core crates.
//! Stacking racks, rear-panel editing and drawings are not part of this crate.

use cablepath_gear::Gear;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_UNITS: u16 = 60;
pub const MAX_PARTS: u8 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Face {
    Front,
    Rear,
    /// Full depth: occupies the front and the rear.
    Both,
}

impl Face {
    fn clashes(self, other: Face) -> bool {
        self == Face::Both || other == Face::Both || self == other
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "lowercase")]
pub enum Content {
    /// Equipment item id.
    Device(String),
    /// Free text: "Panneau vide", "Tablette"...
    Accessory(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placement {
    pub id: String,
    pub content: Content,
    pub face: Face,
    /// Lowest RU occupied, 1-based from the bottom.
    pub ru: u16,
    pub height: u16,
    /// The width is split in `parts` equal slots; `slot` is the 0-based one used.
    #[serde(default = "one")]
    pub parts: u8,
    #[serde(default)]
    pub slot: u8,
}

fn one() -> u8 {
    1
}

impl Placement {
    /// Highest RU occupied.
    pub fn top(&self) -> u16 {
        self.ru + self.height.saturating_sub(1)
    }
    fn collides(&self, o: &Placement) -> bool {
        let rows = self.ru <= o.top() && o.ru <= self.top();
        // slot intervals [s/p, (s+1)/p) overlap, compared without division
        let (s1, p1, s2, p2) = (
            self.slot as u32,
            self.parts as u32,
            o.slot as u32,
            o.parts as u32,
        );
        let cols = s1 * p2 < (s2 + 1) * p1 && s2 * p1 < (s1 + 1) * p2;
        rows && cols && self.face.clashes(o.face)
    }
    fn shape_error(&self, units: u16) -> Option<String> {
        if self.parts == 0 || self.parts > MAX_PARTS || self.slot >= self.parts {
            return Some(format!(
                "Largeur invalide (case {} sur {}).",
                self.slot as u32 + 1,
                self.parts
            ));
        }
        if self.height == 0 || self.ru == 0 || self.top() > units {
            return Some(format!(
                "Hors baie : U{} \u{e0} U{} dans une baie de {units} U.",
                self.ru,
                self.top()
            ));
        }
        None
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rack {
    pub id: String,
    pub name: String,
    pub units: u16,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub placements: Vec<Placement>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Racks {
    #[serde(default)]
    pub racks: Vec<Rack>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub severity: Severity,
    pub rack: String,
    /// Placement ids concerned.
    pub placements: Vec<String>,
    pub message: String,
}

impl Racks {
    pub fn rack(&self, id: &str) -> Option<&Rack> {
        self.racks.iter().find(|r| r.id == id)
    }

    pub fn add_rack(&mut self, id: &str, name: &str, units: u16) -> Result<(), String> {
        let id = id.trim();
        if id.is_empty() {
            return Err("Identifiant de baie requis.".into());
        }
        if self.rack(id).is_some() {
            return Err(format!(
                "La baie \u{ab}\u{a0}{id}\u{a0}\u{bb} existe d\u{e9}j\u{e0}."
            ));
        }
        if units == 0 || units > MAX_UNITS {
            return Err(format!("Hauteur de baie : 1 \u{e0} {MAX_UNITS} U."));
        }
        self.racks.push(Rack {
            id: id.into(),
            name: if name.trim().is_empty() {
                id.into()
            } else {
                name.trim().into()
            },
            units,
            notes: String::new(),
            placements: Vec::new(),
        });
        Ok(())
    }

    pub fn remove_rack(&mut self, id: &str) {
        self.racks.retain(|r| r.id != id);
    }

    /// Resize a rack. Refused when a placement would end up outside it.
    pub fn resize(&mut self, id: &str, units: u16) -> Result<(), String> {
        if units == 0 || units > MAX_UNITS {
            return Err(format!("Hauteur de baie : 1 \u{e0} {MAX_UNITS} U."));
        }
        let r = self
            .racks
            .iter_mut()
            .find(|r| r.id == id)
            .ok_or("Baie introuvable.")?;
        if let Some(p) = r.placements.iter().find(|p| p.top() > units) {
            return Err(format!(
                "Impossible : {} d\u{e9}passe {units} U (jusqu\u{2019}\u{e0} U{}).",
                label(&p.content),
                p.top()
            ));
        }
        r.units = units;
        Ok(())
    }

    /// Place something. Refused when it is out of the rack, overlaps, or the device is
    /// unknown to `gear` or already placed in any rack.
    pub fn place(&mut self, rack: &str, p: Placement, gear: &Gear) -> Result<(), String> {
        if let Content::Device(d) = &p.content {
            if gear.item(d).is_none() {
                return Err(format!(
                    "L\u{2019}appareil \u{ab}\u{a0}{d}\u{a0}\u{bb} n\u{2019}est pas dans l\u{2019}\u{e9}quipement."
                ));
            }
            if let Some((r, _)) = self.find_device(d) {
                return Err(format!(
                    "\u{ab}\u{a0}{d}\u{a0}\u{bb} est d\u{e9}j\u{e0} plac\u{e9} dans la baie {}.",
                    r.name
                ));
            }
        }
        let r = self
            .racks
            .iter_mut()
            .find(|r| r.id == rack)
            .ok_or("Baie introuvable.")?;
        if p.id.trim().is_empty() || r.placements.iter().any(|x| x.id == p.id) {
            return Err("Identifiant de placement vide ou d\u{e9}j\u{e0} utilis\u{e9}.".into());
        }
        if let Some(e) = p.shape_error(r.units) {
            return Err(e);
        }
        if let Some(o) = r.placements.iter().find(|o| p.collides(o)) {
            return Err(format!(
                "Chevauche {} (U{} \u{e0} U{}).",
                label(&o.content),
                o.ru,
                o.top()
            ));
        }
        r.placements.push(p);
        Ok(())
    }

    /// Move a placement (same rack or another). All-or-nothing.
    pub fn move_to(
        &mut self,
        from_rack: &str,
        placement: &str,
        to_rack: &str,
        ru: u16,
        face: Face,
        slot: u8,
    ) -> Result<(), String> {
        let src = self.rack(from_rack).ok_or("Baie introuvable.")?;
        let mut p = src
            .placements
            .iter()
            .find(|p| p.id == placement)
            .cloned()
            .ok_or("Placement introuvable.")?;
        let dst = self
            .rack(to_rack)
            .ok_or("Baie de destination introuvable.")?;
        p.ru = ru;
        p.face = face;
        p.slot = slot;
        if let Some(e) = p.shape_error(dst.units) {
            return Err(e);
        }
        if let Some(o) = dst
            .placements
            .iter()
            .filter(|o| !(from_rack == to_rack && o.id == p.id))
            .find(|o| p.collides(o))
        {
            return Err(format!(
                "Chevauche {} (U{} \u{e0} U{}).",
                label(&o.content),
                o.ru,
                o.top()
            ));
        }
        self.remove_placement(from_rack, placement);
        let d = self.racks.iter_mut().find(|r| r.id == to_rack).unwrap();
        d.placements.push(p);
        Ok(())
    }

    pub fn remove_placement(&mut self, rack: &str, placement: &str) {
        if let Some(r) = self.racks.iter_mut().find(|r| r.id == rack) {
            r.placements.retain(|p| p.id != placement);
        }
    }

    /// Rack and placement of an equipment item, if placed.
    pub fn find_device(&self, item: &str) -> Option<(&Rack, &Placement)> {
        self.racks.iter().find_map(|r| {
            r.placements
                .iter()
                .find(|p| matches!(&p.content, Content::Device(d) if d == item))
                .map(|p| (r, p))
        })
    }

    /// Equipment items that sit in no rack.
    pub fn unplaced<'a>(&self, gear: &'a Gear) -> Vec<&'a str> {
        gear.items
            .iter()
            .filter(|i| self.find_device(&i.id).is_none())
            .map(|i| i.id.as_str())
            .collect()
    }

    /// Findings for the whole document, errors first.
    pub fn check(&self, gear: &Gear) -> Vec<Finding> {
        let mut out = Vec::new();
        let mut seen: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for r in &self.racks {
            for (i, p) in r.placements.iter().enumerate() {
                if let Some(e) = p.shape_error(r.units) {
                    out.push(Finding {
                        severity: Severity::Error,
                        rack: r.id.clone(),
                        placements: vec![p.id.clone()],
                        message: format!("{} : {e}", label(&p.content)),
                    });
                }
                for o in &r.placements[i + 1..] {
                    if p.collides(o) {
                        out.push(Finding {
                            severity: Severity::Error,
                            rack: r.id.clone(),
                            placements: vec![p.id.clone(), o.id.clone()],
                            message: format!(
                                "{} et {} se chevauchent (U{} \u{e0} U{}).",
                                label(&p.content),
                                label(&o.content),
                                p.ru.max(o.ru),
                                p.top().min(o.top())
                            ),
                        });
                    }
                }
                if let Content::Device(d) = &p.content {
                    seen.entry(d.as_str()).or_default().push(r.id.as_str());
                    if gear.item(d).is_none() {
                        out.push(Finding {
                            severity: Severity::Warning,
                            rack: r.id.clone(),
                            placements: vec![p.id.clone()],
                            message: format!(
                                "\u{ab}\u{a0}{d}\u{a0}\u{bb} n\u{2019}est plus dans l\u{2019}\u{e9}quipement."
                            ),
                        });
                    }
                }
            }
        }
        for (d, racks) in seen.into_iter().filter(|(_, v)| v.len() > 1) {
            out.push(Finding {
                severity: Severity::Error,
                rack: racks[0].into(),
                placements: Vec::new(),
                message: format!(
                    "\u{ab}\u{a0}{d}\u{a0}\u{bb} est plac\u{e9} {} fois.",
                    racks.len()
                ),
            });
        }
        out.sort_by(|a, b| (a.severity, &a.rack).cmp(&(b.severity, &b.rack)));
        out
    }
}

impl Rack {
    /// RU that carry at least one placement on any face.
    pub fn used_units(&self) -> u16 {
        (1..=self.units)
            .filter(|u| self.placements.iter().any(|p| p.ru <= *u && *u <= p.top()))
            .count() as u16
    }
    pub fn free_units(&self) -> u16 {
        self.units - self.used_units()
    }
    /// RU where something could still go full width and full depth.
    pub fn free_runs(&self) -> Vec<(u16, u16)> {
        let mut runs = Vec::new();
        let mut start = None;
        for u in 1..=self.units + 1 {
            let busy = u > self.units || self.placements.iter().any(|p| p.ru <= u && u <= p.top());
            match (busy, start) {
                (false, None) => start = Some(u),
                (true, Some(s)) => {
                    runs.push((s, u - 1));
                    start = None;
                }
                _ => {}
            }
        }
        runs
    }
}

fn label(c: &Content) -> String {
    match c {
        Content::Device(d) => d.clone(),
        Content::Accessory(a) => a.clone(),
    }
}

fn face_text(f: Face) -> &'static str {
    match f {
        Face::Front => "Avant",
        Face::Rear => "Arri\u{e8}re",
        Face::Both => "Pleine profondeur",
    }
}

fn csv_cell(s: &str) -> String {
    let s = if s.starts_with(['=', '+', '-', '@']) {
        format!("'{s}")
    } else {
        s.to_string()
    };
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

/// Rack list, top to bottom: one line per placement.
pub fn rack_list_csv(racks: &Racks, gear: &Gear) -> String {
    let mut out = String::from("Baie,U bas,U haut,Face,Largeur,\u{c9}l\u{e9}ment,Mod\u{e8}le\n");
    for r in &racks.racks {
        let mut ps: Vec<&Placement> = r.placements.iter().collect();
        ps.sort_by(|a, b| b.ru.cmp(&a.ru).then(a.slot.cmp(&b.slot)));
        for p in ps {
            let (name, model) = match &p.content {
                Content::Device(d) => match gear.item(d) {
                    Some(i) => (
                        i.name.clone(),
                        format!("{} {}", i.mfr, i.model).trim().to_string(),
                    ),
                    None => (d.clone(), String::new()),
                },
                Content::Accessory(a) => (a.clone(), String::new()),
            };
            let width = if p.parts == 1 {
                "Pleine".to_string()
            } else {
                format!("{}/{}", p.slot as u32 + 1, p.parts)
            };
            let line = [
                r.name.as_str(),
                &p.ru.to_string(),
                &p.top().to_string(),
                face_text(p.face),
                &width,
                &name,
                &model,
            ]
            .map(csv_cell)
            .join(",");
            out.push_str(&line);
            out.push('\n');
        }
    }
    out
}

#[cfg(test)]
mod tests;
