//! Totals per department, category and type (ADR-0015 §3).

use crate::Category;
use cablepath_domain::MAX_EXACT_UM;
use std::collections::BTreeMap;

/// Where a cable's length comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LengthKind {
    /// Its own trace.
    Measured,
    /// Another cable's measured trace.
    SamePath,
    /// The pull sheet's length cell: provisional.
    Sheet,
    /// The LED wall planner: provisional.
    Estimated,
    /// A patch cable inside one rack: counted, no length.
    InRack,
    /// Nothing gives one: counted, no length.
    Missing,
}

impl LengthKind {
    pub fn code(self) -> &'static str {
        match self {
            LengthKind::Measured => "measured",
            LengthKind::SamePath => "same_path",
            LengthKind::Sheet => "sheet",
            LengthKind::Estimated => "estimated",
            LengthKind::InRack => "in_rack",
            LengthKind::Missing => "none",
        }
    }

    /// A length nobody measured on the drawing.
    pub fn is_provisional(self) -> bool {
        matches!(self, LengthKind::Sheet | LengthKind::Estimated)
    }
}

/// A cable with the length and stock pieces the caller worked out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SizedCable {
    pub department: Option<String>,
    pub category: Category,
    pub cable_type: Option<String>,
    pub kind: LengthKind,
    pub length_um: Option<i64>,
    /// Catalog the pieces come from.
    pub catalog: Option<String>,
    pub pieces: Vec<i64>,
}

/// Counts by length kind, and the two length totals, never added together.
/// A total is `None` when it would pass 2^53 µm (refused, never rounded).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Totals {
    pub cables: u32,
    pub measured: u32,
    pub same_path: u32,
    pub sheet: u32,
    pub estimated: u32,
    pub in_rack: u32,
    pub no_length: u32,
    pub measured_um: Option<i64>,
    pub provisional_um: Option<i64>,
    /// Cables with a length but no stock piece (no type, or a type without
    /// standard lengths).
    pub without_stock: u32,
}

impl Default for Totals {
    fn default() -> Self {
        Totals {
            cables: 0,
            measured: 0,
            same_path: 0,
            sheet: 0,
            estimated: 0,
            in_rack: 0,
            no_length: 0,
            measured_um: Some(0),
            provisional_um: Some(0),
            without_stock: 0,
        }
    }
}

impl Totals {
    fn add(&mut self, c: &SizedCable) {
        self.cables += 1;
        *match c.kind {
            LengthKind::Measured => &mut self.measured,
            LengthKind::SamePath => &mut self.same_path,
            LengthKind::Sheet => &mut self.sheet,
            LengthKind::Estimated => &mut self.estimated,
            LengthKind::InRack => &mut self.in_rack,
            LengthKind::Missing => &mut self.no_length,
        } += 1;
        let Some(um) = c.length_um else { return };
        let sum = if c.kind.is_provisional() {
            &mut self.provisional_um
        } else {
            &mut self.measured_um
        };
        *sum = sum
            .and_then(|s| s.checked_add(um))
            .filter(|s| *s <= MAX_EXACT_UM);
        if c.pieces.is_empty() {
            self.without_stock += 1;
        }
    }
}

/// Stock pieces of one length: for measured cables, and for provisional ones.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StockNeed {
    pub catalog: String,
    pub length_um: i64,
    pub measured: u32,
    pub provisional: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypeNeeds {
    /// `None`: no cable type chosen.
    pub cable_type: Option<String>,
    pub totals: Totals,
    /// Shortest first.
    pub stock: Vec<StockNeed>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CategoryNeeds {
    pub category: Category,
    pub totals: Totals,
    pub types: Vec<TypeNeeds>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DepartmentNeeds {
    /// `None`: no department known.
    pub key: Option<String>,
    pub totals: Totals,
    pub categories: Vec<CategoryNeeds>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Needs {
    pub totals: Totals,
    pub departments: Vec<DepartmentNeeds>,
}

fn totals(cables: &[&SizedCable]) -> Totals {
    let mut t = Totals::default();
    cables.iter().for_each(|c| t.add(c));
    t
}

/// `cables` split by `key`, groups in key order, cables in list order.
fn split<'a, K: Ord>(
    cables: &[&'a SizedCable],
    key: impl Fn(&SizedCable) -> K,
) -> BTreeMap<K, Vec<&'a SizedCable>> {
    let mut out: BTreeMap<K, Vec<&SizedCable>> = BTreeMap::new();
    for c in cables {
        out.entry(key(c)).or_default().push(c);
    }
    out
}

fn stock(cables: &[&SizedCable]) -> Vec<StockNeed> {
    let mut lines: BTreeMap<(i64, &str), (u32, u32)> = BTreeMap::new();
    for c in cables {
        for um in &c.pieces {
            let n = lines
                .entry((*um, c.catalog.as_deref().unwrap_or("")))
                .or_default();
            if c.kind.is_provisional() {
                n.1 += 1;
            } else {
                n.0 += 1;
            }
        }
    }
    lines
        .into_iter()
        .map(
            |((length_um, catalog), (measured, provisional))| StockNeed {
                catalog: catalog.to_string(),
                length_um,
                measured,
                provisional,
            },
        )
        .collect()
}

/// Add the cables up per department, category and type. Departments follow
/// `order`, then any other key by name, then the cables without one.
pub fn roll_up(cables: &[SizedCable], order: &[String]) -> Needs {
    let all: Vec<&SizedCable> = cables.iter().collect();
    let rank = |c: &SizedCable| {
        let at = |k: &String| order.iter().position(|o| o == k).unwrap_or(order.len());
        let key = c.department.clone();
        (key.is_none(), key.as_ref().map_or(0, at), key)
    };
    // Types differ by name without case; no type comes last.
    let type_key = |c: &SizedCable| {
        let t = c.cable_type.as_deref().map(|t| t.trim().to_lowercase());
        (t.is_none(), t)
    };
    Needs {
        totals: totals(&all),
        departments: split(&all, rank)
            .into_iter()
            .map(|((_, _, key), dep)| DepartmentNeeds {
                key,
                totals: totals(&dep),
                categories: split(&dep, |c| c.category.clone())
                    .into_iter()
                    .map(|(category, cat)| CategoryNeeds {
                        category,
                        totals: totals(&cat),
                        types: split(&cat, type_key)
                            .into_values()
                            .map(|ty| TypeNeeds {
                                cable_type: ty[0].cable_type.clone(),
                                totals: totals(&ty),
                                stock: stock(&ty),
                            })
                            .collect(),
                    })
                    .collect(),
            })
            .collect(),
    }
}
