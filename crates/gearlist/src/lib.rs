//! Merged gear list (AV OFFICE parity A32, A33, A34, A36; slice D of ADR-0014).
//!
//! The list is derived: equipment is counted from `cablepath_gear::Gear` (single source of
//! truth), and this document stores only what the equipment model cannot hold: the cases,
//! what each case carries, the cable bundles, and the spare percentage. A case line refers
//! to an equipment item by id or is free text (a cable, a stand, a tool). Nothing here
//! invents a weight, a length or a count: the user states them, and a missing value stays
//! empty. No deliveries or logistics (scope decision, ADR-0014). Messages are French,
//! like the other core crates.

use cablepath_gear::Gear;
use cablepath_rack::{Content as RackContent, Racks};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_SPARE_PERCENT: u8 = 100;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "lowercase")]
pub enum Content {
    /// Equipment item id.
    Device(String),
    /// Free text: "Pied de micro", "Rallonge 10 m"...
    Free(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaseLine {
    pub content: Content,
    pub qty: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Case {
    pub id: String,
    pub name: String,
    /// Free text: "Rack", "Flight case", "Malle"...
    #[serde(default)]
    pub kind: String,
    /// Stated gross weight in grams; `None` = not stated.
    #[serde(default)]
    pub weight_g: Option<u32>,
    #[serde(default)]
    pub notes: String,
    /// Rack id when this case is a rack (its devices were taken from the rack planner).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rack: Option<String>,
    #[serde(default)]
    pub lines: Vec<CaseLine>,
}

/// A bundle of identical cables tied together (colour code, length, count).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bundle {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub color: String,
    /// Stated length of one cable in millimetres; `None` = not stated.
    #[serde(default)]
    pub length_mm: Option<u32>,
    /// Number of cables in the bundle.
    pub cables: u32,
    #[serde(default)]
    pub notes: String,
}

/// A software licence the show needs (a media server application, a plug-in): AV OFFICE
/// parity A14. Typed by the user; nothing is looked up or priced.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Licence {
    pub id: String,
    /// "Resolume Arena", "Smode Studio"...
    pub product: String,
    /// Equipment item it runs on, or empty.
    #[serde(default)]
    pub device: String,
    pub qty: u32,
    #[serde(default)]
    pub notes: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GearList {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub licences: Vec<Licence>,
    #[serde(default)]
    pub cases: Vec<Case>,
    #[serde(default)]
    pub bundles: Vec<Bundle>,
    /// Spare cables added per bundle, in percent of its cables, rounded up.
    #[serde(default)]
    pub spare_percent: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Equipment,
    Cases,
    Bundles,
    Spares,
    Licences,
}

/// One line of the merged list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub part: Part,
    pub name: String,
    pub qty: u32,
    /// Case name, or empty.
    pub case: String,
    pub note: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub severity: Severity,
    pub message: String,
}

impl GearList {
    pub fn case(&self, id: &str) -> Option<&Case> {
        self.cases.iter().find(|c| c.id == id)
    }

    pub fn add_case(&mut self, id: &str, name: &str, kind: &str) -> Result<(), String> {
        let id = id.trim();
        if id.is_empty() {
            return Err("Identifiant de caisse requis.".into());
        }
        if self.case(id).is_some() {
            return Err(format!(
                "La caisse \u{ab}\u{a0}{id}\u{a0}\u{bb} existe d\u{e9}j\u{e0}."
            ));
        }
        let name = name.trim();
        self.cases.push(Case {
            id: id.into(),
            name: if name.is_empty() {
                id.into()
            } else {
                name.into()
            },
            kind: kind.trim().into(),
            weight_g: None,
            notes: String::new(),
            rack: None,
            lines: Vec::new(),
        });
        Ok(())
    }

    /// Add one case per number of a range: `prefix` + number, for example "Caisse 7".
    /// All or nothing: an id already in use refuses the whole range.
    pub fn add_numbered_cases(
        &mut self,
        prefix: &str,
        range: &str,
        kind: &str,
    ) -> Result<usize, String> {
        let prefix = prefix.trim();
        if prefix.is_empty() {
            return Err("Pr\u{e9}fixe de caisse requis.".into());
        }
        let numbers = expand_range(range)?;
        let ids: Vec<String> = numbers.iter().map(|n| format!("{prefix}-{n}")).collect();
        if let Some(dup) = ids.iter().find(|id| self.case(id).is_some()) {
            return Err(format!(
                "La caisse \u{ab}\u{a0}{dup}\u{a0}\u{bb} existe d\u{e9}j\u{e0}."
            ));
        }
        for (id, n) in ids.iter().zip(&numbers) {
            self.add_case(id, &format!("{prefix} {n}"), kind)?;
        }
        Ok(ids.len())
    }

    /// Make a case out of a rack of the rack planner: one line per device placed in it,
    /// kept in sync by calling this again (the rack case is replaced). A device already
    /// in another case refuses the whole operation.
    pub fn add_rack_case(&mut self, racks: &Racks, rack: &str, gear: &Gear) -> Result<(), String> {
        let r = racks.rack(rack).ok_or("Baie introuvable.")?;
        let id = format!("rack-{}", r.id);
        let devices: Vec<&str> = r
            .placements
            .iter()
            .filter_map(|p| match &p.content {
                RackContent::Device(d) => Some(d.as_str()),
                RackContent::Accessory(_) => None,
            })
            .collect();
        for d in &devices {
            if gear.item(d).is_none() {
                return Err(format!(
                    "L\u{2019}appareil \u{ab}\u{a0}{d}\u{a0}\u{bb} n\u{2019}est pas dans l\u{2019}\u{e9}quipement."
                ));
            }
            if let Some(c) = self.case_of(d)
                && c.id != id
            {
                return Err(format!(
                    "L\u{2019}appareil \u{ab}\u{a0}{d}\u{a0}\u{bb} est d\u{e9}j\u{e0} dans la caisse \u{ab}\u{a0}{}\u{a0}\u{bb}.",
                    c.name
                ));
            }
        }
        let mut lines: Vec<CaseLine> = devices
            .iter()
            .map(|d| CaseLine {
                content: Content::Device((*d).to_string()),
                qty: 1,
            })
            .collect();
        for p in &r.placements {
            if let RackContent::Accessory(t) = &p.content {
                lines.push(CaseLine {
                    content: Content::Free(t.clone()),
                    qty: 1,
                });
            }
        }
        let keep = self
            .cases
            .iter()
            .find(|c| c.id == id)
            .map(|c| (c.weight_g, c.notes.clone()));
        self.cases.retain(|c| c.id != id);
        self.cases.push(Case {
            id,
            name: r.name.clone(),
            kind: "Rack".into(),
            weight_g: keep.as_ref().and_then(|k| k.0),
            notes: keep.map(|k| k.1).unwrap_or_default(),
            rack: Some(r.id.clone()),
            lines,
        });
        Ok(())
    }

    /// Cases for LED tiles: `tiles` tiles packed `per_case` to a case (the user states the
    /// packing; nothing is assumed). The last case holds the remainder.
    pub fn add_led_cases(
        &mut self,
        label: &str,
        tiles: u32,
        per_case: u32,
        prefix: &str,
    ) -> Result<usize, String> {
        let (label, prefix) = (label.trim(), prefix.trim());
        if label.is_empty() || prefix.is_empty() {
            return Err("D\u{e9}signation et pr\u{e9}fixe requis.".into());
        }
        if tiles == 0 || per_case == 0 {
            return Err(
                "Le nombre de dalles et de dalles par caisse doivent \u{ea}tre d'au moins 1."
                    .into(),
            );
        }
        let count = tiles.div_ceil(per_case);
        let ids: Vec<String> = (1..=count).map(|n| format!("{prefix}-{n}")).collect();
        if let Some(dup) = ids.iter().find(|id| self.case(id).is_some()) {
            return Err(format!(
                "La caisse \u{ab}\u{a0}{dup}\u{a0}\u{bb} existe d\u{e9}j\u{e0}."
            ));
        }
        let mut left = tiles;
        for (i, id) in ids.iter().enumerate() {
            let qty = left.min(per_case);
            left -= qty;
            self.cases.push(Case {
                id: id.clone(),
                name: format!("{prefix} {}", i + 1),
                kind: "LED".into(),
                weight_g: None,
                notes: String::new(),
                rack: None,
                lines: vec![CaseLine {
                    content: Content::Free(label.to_string()),
                    qty,
                }],
            });
        }
        Ok(ids.len())
    }

    pub fn remove_case(&mut self, id: &str) {
        self.cases.retain(|c| c.id != id);
    }

    pub fn set_weight(&mut self, id: &str, weight_g: Option<u32>) -> Result<(), String> {
        let c = self
            .cases
            .iter_mut()
            .find(|c| c.id == id)
            .ok_or("Caisse introuvable.")?;
        c.weight_g = weight_g;
        Ok(())
    }

    /// Add a line to a case. An equipment item can be in one case only.
    pub fn add_line(
        &mut self,
        case: &str,
        content: Content,
        qty: u32,
        gear: &Gear,
    ) -> Result<(), String> {
        if qty == 0 {
            return Err("La quantit\u{e9} doit \u{ea}tre au moins 1.".into());
        }
        match &content {
            Content::Device(d) => {
                if gear.item(d).is_none() {
                    return Err(format!(
                        "L\u{2019}appareil \u{ab}\u{a0}{d}\u{a0}\u{bb} n\u{2019}est pas dans l\u{2019}\u{e9}quipement."
                    ));
                }
                if let Some(c) = self.cases.iter().find(|c| {
                    c.lines
                        .iter()
                        .any(|l| matches!(&l.content, Content::Device(x) if x == d))
                }) {
                    return Err(format!(
                        "L\u{2019}appareil est d\u{e9}j\u{e0} dans la caisse \u{ab}\u{a0}{}\u{a0}\u{bb}.",
                        c.name
                    ));
                }
            }
            Content::Free(t) if t.trim().is_empty() => {
                return Err("Texte de la ligne requis.".into());
            }
            Content::Free(_) => {}
        }
        let c = self
            .cases
            .iter_mut()
            .find(|c| c.id == case)
            .ok_or("Caisse introuvable.")?;
        c.lines.push(CaseLine { content, qty });
        Ok(())
    }

    pub fn remove_line(&mut self, case: &str, index: usize) {
        if let Some(c) = self.cases.iter_mut().find(|c| c.id == case)
            && index < c.lines.len()
        {
            c.lines.remove(index);
        }
    }

    pub fn add_bundle(
        &mut self,
        id: &str,
        name: &str,
        color: &str,
        length_mm: Option<u32>,
        cables: u32,
    ) -> Result<(), String> {
        let id = id.trim();
        if id.is_empty() {
            return Err("Identifiant de bo\u{ee}te requis.".into());
        }
        if self.bundles.iter().any(|b| b.id == id) {
            return Err(format!(
                "Le paquet \u{ab}\u{a0}{id}\u{a0}\u{bb} existe d\u{e9}j\u{e0}."
            ));
        }
        if cables == 0 {
            return Err("Un paquet contient au moins un c\u{e2}ble.".into());
        }
        let name = name.trim();
        self.bundles.push(Bundle {
            id: id.into(),
            name: if name.is_empty() {
                id.into()
            } else {
                name.into()
            },
            color: color.trim().into(),
            length_mm,
            cables,
            notes: String::new(),
        });
        Ok(())
    }

    pub fn remove_bundle(&mut self, id: &str) {
        self.bundles.retain(|b| b.id != id);
    }

    /// Add a software licence line. `device` is an equipment item id or empty.
    pub fn add_licence(
        &mut self,
        id: &str,
        product: &str,
        device: &str,
        qty: u32,
        gear: &Gear,
    ) -> Result<(), String> {
        let (id, product, device) = (id.trim(), product.trim(), device.trim());
        if id.is_empty() || product.is_empty() {
            return Err("Nom du logiciel requis.".into());
        }
        if qty == 0 {
            return Err("Une licence compte au moins un exemplaire.".into());
        }
        if self.licences.iter().any(|l| l.id == id) {
            return Err(format!("La licence \u{ab}\u{a0}{id}\u{a0}\u{bb} existe d\u{e9}j\u{e0}."));
        }
        if !device.is_empty() && gear.item(device).is_none() {
            return Err(format!(
                "L\u{2019}appareil \u{ab}\u{a0}{device}\u{a0}\u{bb} n\u{2019}est pas dans l\u{2019}\u{e9}quipement."
            ));
        }
        self.licences.push(Licence {
            id: id.into(),
            product: product.into(),
            device: device.into(),
            qty,
            notes: String::new(),
        });
        Ok(())
    }

    pub fn remove_licence(&mut self, id: &str) {
        self.licences.retain(|l| l.id != id);
    }

    pub fn set_spare_percent(&mut self, percent: u8) -> Result<(), String> {
        if percent > MAX_SPARE_PERCENT {
            return Err(format!(
                "Le pourcentage de rechange va de 0 \u{e0} {MAX_SPARE_PERCENT}."
            ));
        }
        self.spare_percent = percent;
        Ok(())
    }

    /// Spare cables for a bundle: the percentage of its cables, rounded up.
    pub fn spares_for(&self, b: &Bundle) -> u32 {
        let n = b.cables as u64 * self.spare_percent as u64;
        n.div_ceil(100) as u32
    }

    /// Case id carrying an equipment item, if any.
    pub fn case_of(&self, item: &str) -> Option<&Case> {
        self.cases.iter().find(|c| {
            c.lines
                .iter()
                .any(|l| matches!(&l.content, Content::Device(d) if d == item))
        })
    }

    /// Items of the equipment list that no case carries.
    pub fn uncased<'a>(&self, gear: &'a Gear) -> Vec<&'a str> {
        gear.items
            .iter()
            .filter(|i| self.case_of(&i.id).is_none())
            .map(|i| i.id.as_str())
            .collect()
    }

    /// Stated weight of the cases, in grams, and how many cases state none.
    pub fn total_weight(&self) -> (u64, usize) {
        let w = self
            .cases
            .iter()
            .filter_map(|c| c.weight_g)
            .map(u64::from)
            .sum();
        let unknown = self.cases.iter().filter(|c| c.weight_g.is_none()).count();
        (w, unknown)
    }

    /// The merged list: equipment grouped by manufacturer, model and name (case shown when
    /// every item of the group is in the same case), free case lines, cases, bundles, spares.
    pub fn merged(&self, gear: &Gear) -> Vec<Row> {
        let mut rows = Vec::new();
        let mut groups: BTreeMap<(String, String, String), Vec<&str>> = BTreeMap::new();
        for i in &gear.items {
            groups
                .entry((i.mfr.clone(), i.model.clone(), i.name.clone()))
                .or_default()
                .push(&i.id);
        }
        for ((mfr, model, name), ids) in groups {
            let cases: Vec<&str> = ids
                .iter()
                .map(|id| self.case_of(id).map(|c| c.id.as_str()).unwrap_or(""))
                .collect();
            let case = if cases.windows(2).all(|w| w[0] == w[1]) {
                cases[0].to_string()
            } else {
                String::new()
            };
            let label = [mfr.as_str(), model.as_str()]
                .iter()
                .filter(|s| !s.is_empty())
                .fold(name.clone(), |acc, s| format!("{acc} ({s})"));
            rows.push(Row {
                part: Part::Equipment,
                name: label,
                qty: ids.len() as u32,
                case,
                note: String::new(),
            });
        }
        let mut free: BTreeMap<(String, String), u32> = BTreeMap::new();
        for c in &self.cases {
            for l in &c.lines {
                if let Content::Free(t) = &l.content {
                    *free
                        .entry((t.trim().to_string(), c.id.clone()))
                        .or_default() += l.qty;
                }
            }
        }
        for ((name, case), qty) in free {
            rows.push(Row {
                part: Part::Equipment,
                name,
                qty,
                case,
                note: String::new(),
            });
        }
        for c in &self.cases {
            rows.push(Row {
                part: Part::Cases,
                name: c.name.clone(),
                qty: 1,
                case: c.id.clone(),
                note: c.kind.clone(),
            });
        }
        for b in &self.bundles {
            let mut note = b.color.clone();
            if let Some(l) = b.length_mm {
                if !note.is_empty() {
                    note.push_str(" \u{b7} ");
                }
                note.push_str(&format!("{} m", f64::from(l) / 1000.0));
            }
            rows.push(Row {
                part: Part::Bundles,
                name: b.name.clone(),
                qty: b.cables,
                case: String::new(),
                note,
            });
            let s = self.spares_for(b);
            if s > 0 {
                rows.push(Row {
                    part: Part::Spares,
                    name: b.name.clone(),
                    qty: s,
                    case: String::new(),
                    note: format!("{} %", self.spare_percent),
                });
            }
        }
        for l in &self.licences {
            rows.push(Row {
                part: Part::Licences,
                name: l.product.clone(),
                qty: l.qty,
                case: String::new(),
                note: gear.item(&l.device).map(|i| i.name.clone()).unwrap_or_default(),
            });
        }
        // People know a case by its name; the id stays inside the document.
        for r in &mut rows {
            if let Some(c) = self.case(&r.case) {
                r.case = c.name.clone();
            }
        }
        rows
    }

    /// Findings, errors first. Never auto-dismissed.
    pub fn check(&self, gear: &Gear) -> Vec<Finding> {
        let mut out = Vec::new();
        for l in self.licences.iter().filter(|l| !l.device.is_empty() && gear.item(&l.device).is_none()) {
            out.push(Finding {
                severity: Severity::Error,
                message: format!(
                    "Licence \u{ab}\u{a0}{}\u{a0}\u{bb} : l\u{2019}appareil \u{ab}\u{a0}{}\u{a0}\u{bb} n\u{2019}est plus dans l\u{2019}\u{e9}quipement.",
                    l.product, l.device
                ),
            });
        }
        let mut seen: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for c in &self.cases {
            for l in &c.lines {
                if l.qty == 0 {
                    out.push(Finding {
                        severity: Severity::Warning,
                        message: format!("Caisse \u{ab}\u{a0}{}\u{a0}\u{bb} : une ligne a une quantit\u{e9} nulle.", c.name),
                    });
                }
                if let Content::Device(d) = &l.content {
                    if gear.item(d).is_none() {
                        out.push(Finding {
                            severity: Severity::Error,
                            message: format!(
                                "Caisse \u{ab}\u{a0}{}\u{a0}\u{bb} : l\u{2019}appareil \u{ab}\u{a0}{d}\u{a0}\u{bb} n\u{2019}est plus dans l\u{2019}\u{e9}quipement.",
                                c.name
                            ),
                        });
                    }
                    seen.entry(d).or_default().push(&c.name);
                }
            }
        }
        for (d, cases) in seen {
            if cases.len() > 1 {
                out.push(Finding {
                    severity: Severity::Error,
                    message: format!("L\u{2019}appareil \u{ab}\u{a0}{d}\u{a0}\u{bb} est dans plusieurs caisses : {}.", cases.join(", ")),
                });
            }
        }
        let un = self.uncased(gear);
        if !un.is_empty() {
            out.push(Finding {
                severity: Severity::Warning,
                message: format!("{} appareil(s) ne sont dans aucune caisse.", un.len()),
            });
        }
        let (_, unknown) = self.total_weight();
        if unknown > 0 {
            out.push(Finding {
                severity: Severity::Warning,
                message: format!(
                    "{unknown} caisse(s) sans poids indiqu\u{e9} : le total est incomplet."
                ),
            });
        }
        out.sort_by_key(|f| f.severity);
        out
    }
}

/// Numbers of a range text: `7`, `1-20`, `1:60` (a colon reads as "to", like a dash; UNVERIFIED
/// against the AV OFFICE manual) and comma lists such as `1-3,7,10-12`. Ascending, no repeats,
/// at most 999 numbers. Anything else is refused, never guessed.
pub fn expand_range(text: &str) -> Result<Vec<u32>, String> {
    let bad = || format!("Plage illisible : \u{ab}\u{a0}{}\u{a0}\u{bb}.", text.trim());
    let mut out = std::collections::BTreeSet::new();
    for part in text.split(',') {
        let part = part.trim();
        if part.is_empty() {
            return Err(bad());
        }
        let (a, b) = match part.split_once(['-', ':']) {
            Some((a, b)) => (a.trim(), b.trim()),
            None => (part, part),
        };
        let (a, b): (u32, u32) = (a.parse().map_err(|_| bad())?, b.parse().map_err(|_| bad())?);
        if a > b || a == 0 || b > 9999 {
            return Err(bad());
        }
        out.extend(a..=b);
        if out.len() > 999 {
            return Err("Plage trop grande (999 maximum).".into());
        }
    }
    Ok(out.into_iter().collect())
}

fn csv_cell(s: &str) -> String {
    // Cells starting with a formula character are prefixed so a spreadsheet shows text.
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

pub fn part_label(p: Part) -> &'static str {
    match p {
        Part::Equipment => "\u{c9}quipement",
        Part::Cases => "Caisses",
        Part::Bundles => "Paquets de c\u{e2}bles",
        Part::Spares => "Rechange",
        Part::Licences => "Licences logicielles",
    }
}

/// English name of a section (the French one is [`part_label`]).
pub fn part_label_en(p: Part) -> &'static str {
    match p {
        Part::Equipment => "Equipment",
        Part::Cases => "Cases",
        Part::Bundles => "Cable bundles",
        Part::Spares => "Spares",
        Part::Licences => "Software licences",
    }
}

/// The merged rows as text cells (section, item, quantity, case, note), for a printed table.
pub fn gear_list_rows(rows: &[Row], french: bool) -> Vec<Vec<String>> {
    rows.iter()
        .map(|r| {
            vec![
                (if french {
                    part_label(r.part)
                } else {
                    part_label_en(r.part)
                })
                .to_string(),
                r.name.clone(),
                r.qty.to_string(),
                r.case.clone(),
                r.note.clone(),
            ]
        })
        .collect()
}

pub fn gear_list_csv(rows: &[Row]) -> String {
    let mut out = String::from("Section,D\u{e9}signation,Quantit\u{e9},Caisse,Note\n");
    for r in rows {
        let line = [
            part_label(r.part),
            r.name.as_str(),
            &r.qty.to_string(),
            r.case.as_str(),
            r.note.as_str(),
        ]
        .map(csv_cell)
        .join(",");
        out.push_str(&line);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests;
