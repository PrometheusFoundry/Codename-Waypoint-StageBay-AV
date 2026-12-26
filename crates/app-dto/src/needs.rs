//! Cable needs per department and category (ADR-0015). Every count and total
//! comes from the core; the UI shows them and adds nothing up. Lengths are
//! integer micrometres.

use cablepath_needs as n;
use serde::{Deserialize, Serialize};

/// Counts by where the length comes from, and two length totals that are
/// never added together: measured on the drawing, and provisional (pull sheet
/// or LED wall estimate). A total is `None` past the exact limit (2^53 µm).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NeedsTotalsDto {
    /// `measured + same_path + sheet + estimated + in_rack + no_length`.
    pub cables: u32,
    /// Its own trace.
    pub measured: u32,
    /// Follows another cable's trace; in the measured total.
    pub same_path: u32,
    pub sheet: u32,
    pub estimated: u32,
    /// Patch cables inside one rack: counted, no length.
    pub in_rack: u32,
    pub no_length: u32,
    pub measured_um: Option<i64>,
    pub provisional_um: Option<i64>,
    /// Cables with a length but no stock piece chosen.
    pub without_stock: u32,
}

/// Pieces of one stock length: for measured cables and for provisional ones.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NeedsStockDto {
    pub catalog_revision: String,
    pub length_um: i64,
    pub measured: u32,
    pub provisional: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NeedsTypeDto {
    /// `None`: no cable type chosen.
    pub cable_type: Option<String>,
    pub totals: NeedsTotalsDto,
    /// Shortest first.
    pub stock: Vec<NeedsStockDto>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NeedsCategoryDto {
    /// `sdi`, `network`, `power`..., `other:<name>` or `unknown`.
    pub key: String,
    pub name_fr: String,
    pub name_en: String,
    pub totals: NeedsTotalsDto,
    pub types: Vec<NeedsTypeDto>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NeedsDepartmentDto {
    /// A `cable_departments` key; `None`: no department known (listed last).
    pub key: Option<String>,
    pub totals: NeedsTotalsDto,
    pub categories: Vec<NeedsCategoryDto>,
}

/// One physical cable and the records that prove it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NeedsCableDto {
    pub id: String,
    pub from: Option<String>,
    pub to: Option<String>,
    pub cable_type: Option<String>,
    /// Category key.
    pub category: String,
    pub department: Option<String>,
    /// What decided the department: `trace`, `sheet`, `power`, `devices`,
    /// `signal`, `category`, `led_wall` or `none`.
    pub department_from: String,
    /// `measured`, `same_path`, `sheet`, `estimated`, `in_rack` or `none`.
    pub length_from: String,
    /// Required length: slack included on a measured path, never on a sheet
    /// length.
    pub length_um: Option<i64>,
    pub pieces_um: Vec<i64>,
    pub catalog_revision: Option<String>,
    /// Evidence: route, the route whose path is used, sheet line, diagram
    /// links, rack that holds both ends, LED wall cable.
    pub route_id: Option<String>,
    pub path_of: Option<String>,
    pub sheet_id: Option<String>,
    /// The sheet's length cell, as written.
    pub sheet_length: Option<String>,
    pub links: Vec<String>,
    pub rack: Option<String>,
    pub led: Option<String>,
}

/// Something to check. The list still counts the cables concerned.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NeedsFindingDto {
    /// `COUNT_MISMATCH`, `TYPES_DIFFER`, `POSSIBLE_DOUBLE`,
    /// `NUMBER_ENDS_DIFFER`, `AMBIGUOUS_NAME`, `TYPE_CONFLICT`,
    /// `QUANTITY_UNREADABLE`, `QUANTITY_ZERO`, `TRACE_NOT_MEASURED` or
    /// `SHEET_LENGTH_UNREADABLE` (ADR-0015).
    pub code: String,
    /// The cable or sheet line concerned, when there is one.
    pub cable_id: Option<String>,
    /// French, like every core sentence (see `i18n_msg`).
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CableNeedsDto {
    pub rules_version: String,
    pub engine_version: String,
    pub totals: NeedsTotalsDto,
    /// In the project's department order.
    pub departments: Vec<NeedsDepartmentDto>,
    pub cables: Vec<NeedsCableDto>,
    pub findings: Vec<NeedsFindingDto>,
}

impl From<&n::Totals> for NeedsTotalsDto {
    fn from(t: &n::Totals) -> Self {
        NeedsTotalsDto {
            cables: t.cables,
            measured: t.measured,
            same_path: t.same_path,
            sheet: t.sheet,
            estimated: t.estimated,
            in_rack: t.in_rack,
            no_length: t.no_length,
            measured_um: t.measured_um,
            provisional_um: t.provisional_um,
            without_stock: t.without_stock,
        }
    }
}

impl From<&n::DepartmentNeeds> for NeedsDepartmentDto {
    fn from(d: &n::DepartmentNeeds) -> Self {
        NeedsDepartmentDto {
            key: d.key.clone(),
            totals: (&d.totals).into(),
            categories: d
                .categories
                .iter()
                .map(|c| {
                    let (fr, en) = c.category.names();
                    NeedsCategoryDto {
                        key: c.category.key(),
                        name_fr: fr.to_string(),
                        name_en: en.to_string(),
                        totals: (&c.totals).into(),
                        types: c
                            .types
                            .iter()
                            .map(|t| NeedsTypeDto {
                                cable_type: t.cable_type.clone(),
                                totals: (&t.totals).into(),
                                stock: t
                                    .stock
                                    .iter()
                                    .map(|s| NeedsStockDto {
                                        catalog_revision: s.catalog.clone(),
                                        length_um: s.length_um,
                                        measured: s.measured,
                                        provisional: s.provisional,
                                    })
                                    .collect(),
                            })
                            .collect(),
                    }
                })
                .collect(),
        }
    }
}
