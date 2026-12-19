//! Pull list ("liste de sortie"): the cables to take out of the warehouse
//! for a takeoff, per inventory product, checked against `Owned`.
//!
//! Pure and deterministic. Input: the takeoff's stock lines (catalog
//! revision, exact length, piece count) as summed by the engine
//! (`cablepath_domain::summarize`). This module adds no length and changes
//! no calculation: it only maps each line back to the products of the
//! applied inventory that have that exact length, and compares the piece
//! count with their `Owned` sum (display data from the export).
//!
//! A line whose catalog is not this inventory (a library type with its own
//! lengths, an older inventory revision, the built-in catalog) is listed
//! apart with the reason, never matched by guess.

use crate::Inventory;

/// Rules of this module; shown with the pull list and in its export.
pub const PULL_RULES_VERSION: &str = "PULL-2026-12-01";

/// One stock line of the takeoff: `count` pieces of `length_um` from the
/// catalog `catalog_revision`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeededLine {
    pub catalog_revision: String,
    pub length_um: i64,
    pub count: u32,
}

/// A product of the matched length (same as the inventory's).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PullProduct {
    pub product_id: String,
    pub name: String,
    pub owned: i64,
}

/// One line of the pull list: a family and length from the applied
/// inventory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PullLine {
    pub family: &'static str,
    pub connector: &'static str,
    pub length_um: i64,
    /// Pieces the takeoff needs (joined cables count each piece).
    pub needed: u32,
    /// Sum of `Owned` over `products` (from the export; may be 0 or less).
    pub owned: i64,
    /// `needed - max(owned, 0)` when positive, else 0.
    pub shortfall: i64,
    /// Every product with this exact length, in inventory order. Several
    /// products (for example `UG 25'` and `UG 25' @ box`) are all listed:
    /// the crew picks, the app does not.
    pub products: Vec<PullProduct>,
}

impl PullLine {
    pub fn is_short(&self) -> bool {
        self.shortfall > 0
    }
}

/// Why a stock line is not in the inventory part of the pull list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutsideReason {
    /// No inventory is applied.
    NoInventory,
    /// A library type's own lengths (`LIB-…`).
    Library,
    /// An inventory revision other than the applied one (re-calculate).
    OtherInventory,
    /// The applied inventory has no such family or length.
    NotInInventory,
    /// Any other catalog (for example the built-in `CAT-…`).
    OtherCatalog,
}

impl OutsideReason {
    pub fn code(self) -> &'static str {
        match self {
            OutsideReason::NoInventory => "no_inventory",
            OutsideReason::Library => "library",
            OutsideReason::OtherInventory => "other_inventory",
            OutsideReason::NotInInventory => "not_in_inventory",
            OutsideReason::OtherCatalog => "other_catalog",
        }
    }
}

/// A stock line kept outside the inventory part, with the reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutsideLine {
    pub catalog_revision: String,
    pub length_um: i64,
    pub count: u32,
    pub reason: OutsideReason,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PullList {
    /// Applied inventory revision, when there is one.
    pub inventory_revision: Option<String>,
    /// Inventory lines in family-table order, then shortest first.
    pub lines: Vec<PullLine>,
    /// Stock lines that are not from the applied inventory, input order.
    pub outside: Vec<OutsideLine>,
}

impl PullList {
    pub fn short_count(&self) -> usize {
        self.lines.iter().filter(|l| l.is_short()).count()
    }
}

/// Build the pull list. Lines with the same catalog and length are added
/// up (checked; a sum past `u32::MAX` saturates, which no takeoff reaches).
pub fn pull_list(inventory: Option<&Inventory>, needed: &[NeededLine]) -> PullList {
    let mut out = PullList {
        inventory_revision: inventory.map(|i| i.revision.clone()),
        ..PullList::default()
    };
    // (family index, length index) -> pieces
    let mut hits: std::collections::BTreeMap<(usize, usize), u32> = Default::default();
    for n in needed {
        if n.count == 0 {
            continue;
        }
        let outside = |reason| OutsideLine {
            catalog_revision: n.catalog_revision.clone(),
            length_um: n.length_um,
            count: n.count,
            reason,
        };
        let (rev, family) = match n.catalog_revision.split_once('/') {
            Some((r, f)) if r.starts_with("INV-") => (r, f),
            _ => {
                let reason = if n.catalog_revision.starts_with("LIB-") {
                    OutsideReason::Library
                } else {
                    OutsideReason::OtherCatalog
                };
                out.outside.push(outside(reason));
                continue;
            }
        };
        let Some(inv) = inventory else {
            out.outside.push(outside(OutsideReason::NoInventory));
            continue;
        };
        if rev != inv.revision {
            out.outside.push(outside(OutsideReason::OtherInventory));
            continue;
        }
        let found = inv
            .families
            .iter()
            .enumerate()
            .find(|(_, f)| f.name == family)
            .and_then(|(fi, f)| {
                f.lengths
                    .iter()
                    .position(|l| l.length_um == n.length_um)
                    .map(|li| (fi, li))
            });
        match found {
            Some(key) => {
                let e = hits.entry(key).or_default();
                *e = e.saturating_add(n.count);
            }
            None => out.outside.push(outside(OutsideReason::NotInInventory)),
        }
    }
    if let Some(inv) = inventory {
        for ((fi, li), needed) in hits {
            let f = &inv.families[fi];
            let l = &f.lengths[li];
            // A negative `Owned` (sub-rented or over-booked in the export)
            // counts as none on hand.
            let shortfall = i64::from(needed).saturating_sub(l.owned.max(0)).max(0);
            out.lines.push(PullLine {
                family: f.name,
                connector: f.connector,
                length_um: l.length_um,
                needed,
                owned: l.owned,
                shortfall,
                products: l
                    .products
                    .iter()
                    .map(|p| PullProduct {
                        product_id: p.product_id.clone(),
                        name: p.name.clone(),
                        owned: p.owned,
                    })
                    .collect(),
            });
        }
    }
    out
}
