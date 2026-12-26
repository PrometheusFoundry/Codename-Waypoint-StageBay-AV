//! Lines of one or more lists brought together per product.

use crate::identify::{Identity, Kind, department_of, identify};
use crate::list::EquipmentList;
use crate::model::{ModelMatch, kind_of_model, match_model};
use cablepath_pullsheet::normalize;
use std::collections::HashMap;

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
    // Marks that tell two products apart become words: `9'` is not `9"`, `1.5` is not `15`.
    let mut spelled = String::new();
    let mut digit = false;
    let mut chars = name.trim().chars().peekable();
    while let Some(c) = chars.next() {
        let digit_next = chars.peek().is_some_and(char::is_ascii_digit);
        match c {
            '+' => spelled.push_str(" plus "),
            '\'' | '’' | '′' if digit => {
                if chars.next_if(|n| matches!(n, '\'' | '’' | '′')).is_some() {
                    spelled.push_str("in ")
                } else {
                    spelled.push_str("ft ")
                }
            }
            '"' | '”' | '“' | '″' if digit => spelled.push_str("in "),
            '.' | ',' if digit && digit_next => spelled.push('p'),
            '½' => spelled.push_str(" half "),
            c => spelled.push(c),
        }
        digit = c.is_ascii_digit();
    }
    let s = normalize(&spelled).replace('#', "n").replace(' ', "-");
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
    // The list each product was last read in: two files may have one name.
    let mut seen_in: Vec<usize> = Vec::new();
    let mut by_key: HashMap<String, usize> = HashMap::new();
    for (index, (file, list)) in lists.iter().enumerate() {
        for l in &list.lines {
            let Some(quantity) = l.quantity else { continue };
            // The maker and part columns belong to the name when the name leaves them out. A
            // part that is only figures is a stock number, not a model.
            let written = normalize(&l.name);
            let missing = |c: &str| !c.is_empty() && !written.contains(&normalize(c));
            let model_code = l.part.chars().any(char::is_alphabetic);
            let extra: Vec<&str> = [
                Some(l.manufacturer.as_str()).filter(|m| missing(m)),
                Some(l.part.as_str()).filter(|p| model_code && missing(p)),
            ]
            .into_iter()
            .flatten()
            .collect();
            let name = if extra.is_empty() {
                l.name.clone()
            } else {
                format!("{} / {}", l.name, extra.join(" "))
            };
            let source = Source {
                file: file.to_string(),
                row: l.row,
                page: l.page,
                quantity,
            };
            let mut key = slug(&name);
            if key.is_empty() {
                // No letter or figure we can spell: still a product, keyed by its place.
                key = format!("ligne-{}", l.row);
            }
            if let Some(&i) = by_key.get(&key) {
                let p = &mut out[i];
                p.quantity = p.quantity.saturating_add(quantity);
                p.in_several_files |= seen_in[i] != index;
                seen_in[i] = index;
                p.sources.push(source);
                continue;
            }
            by_key.insert(key.clone(), out.len());
            seen_in.push(index);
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
                preselected: identity.kind.is_device() && identity.sure
                    || matches!(model, ModelMatch::Exact(_)),
                identity,
                model,
                sources: vec![source],
                in_several_files: false,
            });
        }
    }
    out
}
