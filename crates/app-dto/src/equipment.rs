//! Serde shapes of the equipment library and its staged import (ADR-0013).
//! Weights are whole grams and sizes whole millimetres, as the core stores them.
//! Raw values from the source file are shown as text, never re-computed.

use serde::{Deserialize, Serialize};

/// One equipment type of the library, at its current revision.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EquipmentTypeDto {
    pub id: String,
    pub manufacturer: String,
    pub name: String,
    pub fixture_type_id: String,
    pub revision: i64,
    pub source_kind: String,
    pub applied_at: String,
    /// `None` when the file gave no usable weight (never filled in).
    pub weight_g: Option<i64>,
    /// Department key of an inventory item (keyword guess); empty for other sources.
    #[serde(default)]
    pub department: String,
    /// Modes as `(name, channel count)`.
    pub modes: Vec<(String, u32)>,
    /// Slot names per mode, as `(mode, names)`. A mode of a type stored before names were kept has
    /// none: re-import the file.
    #[serde(default)]
    pub mode_slots: Vec<(String, Vec<String>)>,
    /// Reader warnings kept with the type.
    pub warnings: Vec<String>,
}

/// One row of a staged import: what would happen to one fixture type.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StagedEquipmentRowDto {
    pub position: i64,
    /// `add`, `changed` or `unchanged`.
    pub op: String,
    pub type_id: String,
    pub manufacturer: String,
    pub name: String,
    /// `pending`, `accept` or `skip`.
    pub decision: String,
    /// Library revision the diff was computed against (`changed` only).
    pub base_revision: Option<i64>,
    /// Names of the fields that differ (`changed` only).
    pub changed_fields: Vec<String>,
    /// Stored and incoming value of each differing field, as JSON text.
    pub before_after: Vec<(String, String, String)>,
    pub weight_g: Option<i64>,
    pub modes: Vec<(String, u32)>,
    pub warnings: Vec<String>,
}

/// A staged import under review. Nothing of it is in the library yet.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StagedEquipmentImportDto {
    pub batch_id: String,
    pub source_name: String,
    pub source_sha256: String,
    /// `staged`, `applied` or `discarded`.
    pub status: String,
    pub rows: Vec<StagedEquipmentRowDto>,
    /// Reader warnings of the file (unsafe archive entries, unknown elements) and duplicates.
    pub notes: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EquipmentApplyDto {
    pub added: usize,
    pub revised: usize,
    pub skipped: usize,
}
