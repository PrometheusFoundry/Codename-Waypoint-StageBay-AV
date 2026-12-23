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

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GearList {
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
}

/// One line of the merged list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub part: Part,
    pub name: String,
    pub qty: u32,
    /// Case id, or empty.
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
            lines: Vec::new(),
        });
        Ok(())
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
        if let Some(c) = self.cases.iter_mut().find(|c| c.id == case) {
            if index < c.lines.len() {
                c.lines.remove(index);
            }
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
                note.push_str(&format!("{} mm", l));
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
        rows
    }

    /// Findings, errors first. Never auto-dismissed.
    pub fn check(&self, gear: &Gear) -> Vec<Finding> {
        let mut out = Vec::new();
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
    }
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
