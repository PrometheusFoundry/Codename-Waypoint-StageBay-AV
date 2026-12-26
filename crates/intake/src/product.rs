//! Lines of one or more lists brought together per product.

use crate::identify::{Identity, Kind, department_of, identify};
use crate::list::EquipmentList;
use crate::model::{ModelMatch, kind_of_model, match_model};
use cablepath_pullsheet::normalize;

/// Up to this many units each one becomes its own item on the diagram; above, one item
/// stands for the lot.
pub const MAX_UNITS: u32 = 50;

/// Where a product was read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub file: String,
    pub row: usize,
    pub page: Option<u32>,
    pub quantity: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Product {
    /// Stable key made from the written name.
    pub key: String,
    /// The name as written on its first line.
    pub name: String,
    /// Brand and model when the name gives them, else the name.
    pub short: String,
    pub quantity: u32,
    pub identity: Identity,
    pub model: ModelMatch,
    pub sources: Vec<Source>,
    /// The same product is in more than one file: two versions of one list would count twice.
    pub in_several_files: bool,
    /// Ticked when the review opens.
    pub preselected: bool,
}

impl Product {
    /// The items to place: (stable id, name).
    pub fn units(&self) -> Vec<(String, String)> {
        if self.quantity > MAX_UNITS {
            return vec![(
                format!("ps-{}-lot", self.key),
                format!("{} ×{}", self.short, self.quantity),
            )];
        }
        (1..=self.quantity)
            .map(|n| {
                let name = if self.quantity == 1 {
                    self.short.clone()
                } else {
                    format!("{} {n}", self.short)
                };
                (format!("ps-{}-{n}", self.key), name)
            })
            .collect()
    }
}

/// `projecteur-video-barco-hdx-w20`. A long name is cut and ends with a checksum of the
/// whole, so two long names never share a key.
fn slug(name: &str) -> String {
    let s = normalize(name).replace('#', "n").replace(' ', "-");
    if s.len() <= 48 {
        return s;
    }
    let hash = s.bytes().fold(0x811c_9dc5u32, |h, b| {
        (h ^ b as u32).wrapping_mul(0x0100_0193)
    });
    format!("{}-{hash:08x}", s[..40].trim_end_matches('-'))
}

fn short(name: &str) -> String {
    name.split_once(" / ")
        .or_else(|| name.split_once("/ "))
        .map(|(_, b)| b.trim())
        .filter(|b| b.len() >= 3 && b.chars().any(char::is_alphabetic))
        .unwrap_or(name.trim())
        .to_string()
}

/// Every product of the lists, in the order it is first written.
pub fn products(lists: &[(&str, &EquipmentList)]) -> Vec<Product> {
    let mut out: Vec<Product> = Vec::new();
    for (file, list) in lists {
        for l in &list.lines {
            let Some(quantity) = l.quantity else { continue };
            // The maker's column belongs to the name when the name leaves it out.
            let has_maker = l.manufacturer.is_empty()
                || normalize(&l.name).contains(&normalize(&l.manufacturer));
            let name = if has_maker {
                l.name.clone()
            } else {
                format!("{} / {} {}", l.name, l.manufacturer, l.part)
                    .trim()
                    .to_string()
            };
            let source = Source {
                file: file.to_string(),
                row: l.row,
                page: l.page,
                quantity,
            };
            let key = slug(&name);
            if key.is_empty() {
                continue;
            }
            if let Some(p) = out.iter_mut().find(|p| p.key == key) {
                p.quantity = p.quantity.saturating_add(quantity);
                p.in_several_files |= p.sources.iter().any(|s| s.file != *file);
                p.sources.push(source);
                continue;
            }
            let mut identity = identify(&name, department_of(&l.section));
            let model = match_model(&name, identity.kind);
            if identity.kind == Kind::Unknown
                && let ModelMatch::Exact(id) = &model
                && let Some(kind) = kind_of_model(id)
            {
                identity.kind = kind;
                identity.sure = true;
                identity.department = kind.department().unwrap_or(identity.department);
            }
            out.push(Product {
                key,
                short: short(&name),
                name,
                quantity,
                preselected: identity.kind.is_device() || matches!(model, ModelMatch::Exact(_)),
                identity,
                model,
                sources: vec![source],
                in_several_files: false,
            });
        }
    }
    out
}
