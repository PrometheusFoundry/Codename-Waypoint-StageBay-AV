//! Equipment library: the shape StageBay stores for a fixture type, built from
//! a parsed GDTF file, and a pure diff of incoming types against stored ones.
//!
//! Units are explicit: weights are whole grams and sizes whole millimetres, each
//! converted from the file's kilograms and metres by one named function that
//! rounds to the nearest unit and refuses values that are not finite or are
//! negative. The unconverted file values stay in `raw` so a review can see both.
//!
//! The diff never deletes. A type that is in storage but not in the import is
//! simply not mentioned. Every change is a proposal; applying it is the store's
//! job, under the user's per-row decision (ADR-0013).

pub mod inventory;

use std::collections::BTreeMap;

use cablepath_gdtf::FixtureType;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const SOURCE_GDTF: &str = "gdtf";
const MAX_REASONABLE_G: f64 = 1.0e9; // 1,000 tonnes
const MAX_REASONABLE_MM: f64 = 1.0e9; // 1,000 km

/// Kilograms (as in a GDTF file) to whole grams, nearest. `None` for NaN, infinity, negative or absurd.
pub fn kg_to_g(kg: f64) -> Option<i64> {
    let g = kg * 1000.0;
    (g.is_finite() && (0.0..=MAX_REASONABLE_G).contains(&g)).then(|| g.round() as i64)
}

/// Metres (as in a GDTF file) to whole millimetres, nearest.
pub fn m_to_mm(m: f64) -> Option<i64> {
    let mm = m * 1000.0;
    (mm.is_finite() && (0.0..=MAX_REASONABLE_MM).contains(&mm)).then(|| mm.round() as i64)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModeSummary {
    pub name: String,
    pub channel_count: u32,
    /// Highest used slot per DMX break (break number to slot count), as the file declared.
    pub footprint_by_break: BTreeMap<u32, u16>,
    /// Name of each DMX slot of the lowest break, slot 1 first (`gdtf::slot_names`). Empty for
    /// types stored before names were kept: re-import the file to fill it.
    #[serde(default)]
    pub slot_names: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Body {
    pub name: String,
    pub length_mm: i64,
    pub width_mm: i64,
    pub height_mm: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EquipmentType {
    /// Stable id derived from manufacturer, name and the file's fixture type id.
    pub id: String,
    pub source_kind: String,
    pub manufacturer: String,
    pub name: String,
    pub short_name: String,
    pub long_name: String,
    pub fixture_type_id: String,
    pub weight_g: Option<i64>,
    pub bodies: Vec<Body>,
    pub modes: Vec<ModeSummary>,
    /// `PhysicalDescriptions/Properties` children exactly as the file spelled them
    /// (power, temperature, ...). Power is not typed yet (ADR-0013).
    pub raw_properties: Vec<(String, BTreeMap<String, String>)>,
    /// What the source reader complained about, plus any value dropped by conversion.
    pub warnings: Vec<String>,
    /// SHA-256 of the source file. Evidence only: not compared by the diff.
    pub source_sha256: String,
}

/// Stable id: first 16 hex digits of SHA-256 over manufacturer, name and fixture type id.
pub fn type_id(manufacturer: &str, name: &str, fixture_type_id: &str) -> String {
    let mut h = Sha256::new();
    for part in [manufacturer, name, fixture_type_id] {
        h.update(part.as_bytes());
        h.update([0u8]);
    }
    let d = h.finalize();
    let hex: String = d.iter().take(8).map(|b| format!("{b:02x}")).collect();
    format!("eq-{hex}")
}

/// Build the stored shape from a parsed GDTF fixture type.
pub fn from_gdtf(ft: &FixtureType) -> EquipmentType {
    let mut warnings = ft.warnings.clone();
    let weight_g = match ft.weight_kg {
        Some(kg) => {
            let g = kg_to_g(kg);
            if g.is_none() {
                warnings.push(format!("weight {kg} kg is not usable; left unset"));
            }
            g
        }
        None => None,
    };
    let mut bodies = Vec::new();
    for m in &ft.models {
        match (m_to_mm(m.length_m), m_to_mm(m.width_m), m_to_mm(m.height_m)) {
            (Some(l), Some(w), Some(h)) => bodies.push(Body {
                name: m.name.clone(),
                length_mm: l,
                width_mm: w,
                height_mm: h,
            }),
            _ => warnings.push(format!(
                "model '{}' has a size that is not usable; left out",
                m.name
            )),
        }
    }
    let modes = ft
        .modes
        .iter()
        .map(|m| ModeSummary {
            name: m.name.clone(),
            channel_count: m.channels.len() as u32,
            footprint_by_break: m.footprint_by_break.clone(),
            slot_names: cablepath_gdtf::slot_names(m),
        })
        .collect();
    EquipmentType {
        id: type_id(&ft.manufacturer, &ft.name, &ft.fixture_type_id),
        source_kind: SOURCE_GDTF.to_string(),
        manufacturer: ft.manufacturer.clone(),
        name: ft.name.clone(),
        short_name: ft.short_name.clone(),
        long_name: ft.long_name.clone(),
        fixture_type_id: ft.fixture_type_id.clone(),
        weight_g,
        bodies,
        modes,
        raw_properties: ft
            .properties
            .iter()
            .map(|p| (p.name.clone(), p.attrs.clone()))
            .collect(),
        warnings,
        source_sha256: ft.source_sha256.clone(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Op {
    Add,
    Changed,
    Unchanged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub op: Op,
    pub incoming: EquipmentType,
    /// Names of the fields that differ (empty unless `Changed`).
    pub fields: Vec<String>,
}

/// Fields compared by the diff. `source_sha256` and `warnings` are evidence, not data.
fn comparable(t: &EquipmentType) -> serde_json::Value {
    let mut v = serde_json::to_value(t).expect("EquipmentType serializes");
    if let Some(o) = v.as_object_mut() {
        o.remove("source_sha256");
        o.remove("warnings");
    }
    v
}

/// Compare incoming types against the stored current ones, matched by id. Never deletes.
/// Duplicate ids inside `incoming` keep the first and are reported by the caller via `duplicates`.
pub fn diff(stored: &[EquipmentType], incoming: &[EquipmentType]) -> Vec<Change> {
    let by_id: BTreeMap<&str, &EquipmentType> = stored.iter().map(|t| (t.id.as_str(), t)).collect();
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for inc in incoming {
        if !seen.insert(inc.id.clone()) {
            continue;
        }
        match by_id.get(inc.id.as_str()) {
            None => out.push(Change {
                op: Op::Add,
                incoming: inc.clone(),
                fields: vec![],
            }),
            Some(old) => {
                let (a, b) = (comparable(old), comparable(inc));
                let fields: Vec<String> = a
                    .as_object()
                    .into_iter()
                    .flatten()
                    .filter(|(k, v)| b.get(k.as_str()) != Some(v))
                    .map(|(k, _)| k.clone())
                    .collect();
                let op = if fields.is_empty() {
                    Op::Unchanged
                } else {
                    Op::Changed
                };
                out.push(Change {
                    op,
                    incoming: inc.clone(),
                    fields,
                });
            }
        }
    }
    out
}

/// Ids that appear more than once in an import (only the first is staged).
pub fn duplicates(incoming: &[EquipmentType]) -> Vec<String> {
    let mut seen = std::collections::BTreeSet::new();
    let mut dup = Vec::new();
    for t in incoming {
        if !seen.insert(t.id.as_str()) && !dup.contains(&t.id) {
            dup.push(t.id.clone());
        }
    }
    dup
}

#[cfg(test)]
mod tests;
