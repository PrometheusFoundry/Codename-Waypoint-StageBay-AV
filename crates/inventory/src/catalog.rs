//! Whole-catalogue reading of the same product export that [`parse`](crate::parse) turns into
//! cable families (ADR-0013 note: one inventory, two views of one file).
//!
//! Every product row is kept with its typed fields. Nothing is invented:
//! - A zero or blank weight is **unknown** (`weight_g: None`), never 0 g;
//! - A negative `Owned` is kept as read and flagged, never clamped;
//! - `Sort` and the package columns are kept raw (their meaning is unconfirmed);
//! - A blank manufacturer or part number stays `None`.
//!
//! `Owned` is stock information only and never enters a calculation.

use super::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogItem {
    /// `Product Id`, the stable key.
    pub product_id: String,
    /// The second id column (`Product ID`), kept raw; `None` when absent.
    pub vendor_ref: Option<String>,
    /// Raw `Sort` cell.
    pub sort: Option<String>,
    pub name: String,
    pub manufacturer: Option<String>,
    pub part_no: Option<String>,
    /// Stock information only; may be negative (flagged).
    pub owned: i64,
    pub bin: Option<String>,
    pub serialized: bool,
    /// Raw `Package Id` (`0` or blank means none).
    pub package_id: Option<String>,
    pub is_package: bool,
    /// Whole grams from the kg column; `None` when blank or 0 (unknown).
    pub weight_g: Option<i64>,
    pub has_image: bool,
    /// Review flags such as `negative_owned`.
    pub flags: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Catalog {
    /// Same revision id as [`Inventory::revision`] for the same bytes.
    pub revision: String,
    pub items: Vec<CatalogItem>,
    /// Product ids that appear more than once (only the first row is kept).
    pub duplicate_ids: Vec<String>,
}

fn opt(rec: &[String], col: Option<usize>) -> Option<String> {
    let v = clean(rec.get(col?)?);
    (!v.is_empty()).then(|| v.to_string())
}

fn optional_column(header: &[String], name: &str) -> Option<usize> {
    header
        .iter()
        .position(|h| clean(h.trim_start_matches(BOM)) == name)
}

/// Whole grams from a kg text, rounded to nearest. `None` for blank, zero, negative or not a number.
fn kg_text_to_g(text: &str) -> Option<i64> {
    let kg: f64 = text.parse().ok()?;
    if !kg.is_finite() || kg <= 0.0 || kg > 100_000.0 {
        return None;
    }
    let g = (kg * 1000.0).round();
    (g >= 1.0).then_some(g as i64)
}

/// Read every product row. Required columns: `Product Id`, `Product Name`, `Owned`.
pub fn parse_catalog(bytes: &[u8]) -> Result<Catalog, InventoryError> {
    let text = std::str::from_utf8(bytes).map_err(|_| InventoryError::NotUtf8)?;
    let text = text.strip_prefix(BOM).unwrap_or(text);
    let records = read_records(text)?;
    let header = records.first().ok_or(InventoryError::Empty)?;
    let id_col = column(header, "Product Id")?;
    let name_col = column(header, "Product Name")?;
    let owned_col = column(header, "Owned")?;
    let need = id_col.max(name_col).max(owned_col) + 1;
    let (vendor, sort, maker, part) = (
        optional_column(header, "Product ID"),
        optional_column(header, "Sort"),
        optional_column(header, "Manufacturer"),
        optional_column(header, "Part #"),
    );
    let (bin, ser, pkg, is_pkg, kg, img) = (
        optional_column(header, "Bin"),
        optional_column(header, "Serialized"),
        optional_column(header, "Package Id"),
        optional_column(header, "Is Package"),
        optional_column(header, "Weight (Kg)"),
        optional_column(header, "Has Image"),
    );
    let digest = Sha256::digest(bytes);
    let hex: String = digest.iter().take(6).map(|b| format!("{b:02x}")).collect();

    let mut items = Vec::new();
    let mut seen = BTreeSet::new();
    let mut duplicate_ids = Vec::new();
    for (n, rec) in records.iter().enumerate().skip(1) {
        let record = n + 1;
        if rec.len() < need {
            return Err(InventoryError::ShortRow { record });
        }
        let product_id = clean(&rec[id_col]).to_string();
        if !seen.insert(product_id.clone()) {
            if !duplicate_ids.contains(&product_id) {
                duplicate_ids.push(product_id);
            }
            continue;
        }
        let owned_text = clean(&rec[owned_col]);
        let owned = if owned_text.is_empty() {
            0
        } else {
            owned_text
                .parse::<i64>()
                .map_err(|_| InventoryError::BadOwned {
                    record,
                    value: owned_text.to_string(),
                })?
        };
        let mut flags = Vec::new();
        if owned < 0 {
            flags.push("negative_owned".to_string());
        }
        let package_id = opt(rec, pkg).filter(|p| p != "0");
        items.push(CatalogItem {
            product_id,
            vendor_ref: opt(rec, vendor),
            sort: opt(rec, sort),
            name: clean(&rec[name_col]).to_string(),
            manufacturer: opt(rec, maker),
            part_no: opt(rec, part),
            owned,
            bin: opt(rec, bin),
            serialized: opt(rec, ser).is_some_and(|v| v.eq_ignore_ascii_case("x")),
            package_id,
            is_package: opt(rec, is_pkg).is_some_and(|v| v.eq_ignore_ascii_case("yes")),
            weight_g: opt(rec, kg).and_then(|t| kg_text_to_g(&t)),
            has_image: opt(rec, img).is_some_and(|v| v.eq_ignore_ascii_case("yes")),
            flags,
        });
    }
    Ok(Catalog {
        revision: format!("INV-{hex}"),
        items,
        duplicate_ids,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatalogOp {
    Add,
    Changed,
    Unchanged,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogChange {
    pub op: CatalogOp,
    pub incoming: CatalogItem,
    /// Names of the differing fields (`Changed` only).
    pub fields: Vec<String>,
}

/// Compare an incoming catalogue with the stored current items by `product_id`.
/// Returns the incoming rows' changes plus the stored ids absent from the incoming file
/// (reported, never deleted).
pub fn diff_catalog(
    stored: &[CatalogItem],
    incoming: &[CatalogItem],
) -> (Vec<CatalogChange>, Vec<String>) {
    let by_id: BTreeMap<&str, &CatalogItem> =
        stored.iter().map(|t| (t.product_id.as_str(), t)).collect();
    let mut out = Vec::new();
    for inc in incoming {
        match by_id.get(inc.product_id.as_str()) {
            None => out.push(CatalogChange {
                op: CatalogOp::Add,
                incoming: inc.clone(),
                fields: vec![],
            }),
            Some(old) => {
                let (a, b) = (
                    serde_json::to_value(old).unwrap_or_default(),
                    serde_json::to_value(inc).unwrap_or_default(),
                );
                let fields: Vec<String> = a
                    .as_object()
                    .into_iter()
                    .flatten()
                    .filter(|(k, v)| b.get(k.as_str()) != Some(v))
                    .map(|(k, _)| k.clone())
                    .collect();
                let op = if fields.is_empty() {
                    CatalogOp::Unchanged
                } else {
                    CatalogOp::Changed
                };
                out.push(CatalogChange {
                    op,
                    incoming: inc.clone(),
                    fields,
                });
            }
        }
    }
    let present: BTreeSet<&str> = incoming.iter().map(|t| t.product_id.as_str()).collect();
    let absent = stored
        .iter()
        .filter(|t| !present.contains(t.product_id.as_str()))
        .map(|t| t.product_id.clone())
        .collect();
    (out, absent)
}
