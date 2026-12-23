//! Serde shapes of the stock catalogue (the whole product export) and its staged import.
//! Quantities are display information; nothing here is used in a calculation.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StockItemDto {
    pub id: String,
    pub product_id: String,
    pub name: String,
    pub manufacturer: Option<String>,
    pub part_no: Option<String>,
    /// As read; may be negative (flagged).
    pub owned: i64,
    /// `None` = unknown (the export's 0 is "no weight", not 0 g).
    pub weight_g: Option<i64>,
    pub serialized: bool,
    pub is_package: bool,
    pub bin: Option<String>,
    pub flags: Vec<String>,
    pub revision: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StagedStockRowDto {
    pub position: i64,
    /// `add` or `changed` (unchanged rows are counted, not listed).
    pub op: String,
    pub product_id: String,
    pub name: String,
    pub owned: i64,
    /// `pending`, `accept` or `skip`.
    pub decision: String,
    pub changed_fields: Vec<String>,
}

/// A staged catalogue import under review. Nothing of it is in the catalogue yet.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StagedStockImportDto {
    pub batch_id: String,
    pub source_name: String,
    pub source_sha256: String,
    /// `staged`, `applied` or `discarded`.
    pub status: String,
    pub added: usize,
    pub changed: usize,
    pub unchanged: usize,
    /// Items already in the catalogue but not in this file. They are kept.
    pub absent: usize,
    /// Rows with a negative owned quantity.
    pub negative: usize,
    pub pending: usize,
    /// Add and changed rows, at most `rows_shown` of `added + changed`.
    pub rows: Vec<StagedStockRowDto>,
    pub rows_shown: usize,
    pub notes: Vec<String>,
}
