//! Cable label records from the takeoff rows (module Labels).
//!
//! Fields: `cable`, `from`, `to`, `type`, `connector`, `length`, `status`,
//! `notes`. `length` is the chosen stock length, else the required length.
//! An unresolved cable gets `length` = `?` and `status` = `non résolu`: a
//! label never carries a length the takeoff could not support.

use crate::{ExportError, ExportMeta, cable_rows};
use cablepath_app_dto::ProjectSnapshotDto;
use cablepath_labels::LabelRecord;

/// One record per cable, in snapshot order, `copies` labels each.
pub fn label_records(
    snapshot: &ProjectSnapshotDto,
    meta: &ExportMeta,
    copies: u32,
) -> Result<Vec<LabelRecord>, ExportError> {
    Ok(cable_rows(snapshot, meta)?
        .into_iter()
        .map(|r| {
            let length = if !r.resolved {
                "?".to_string()
            } else if !r.stock_txt.is_empty() {
                r.stock_txt
            } else {
                r.required_txt
            };
            let status = if r.resolved {
                "ok"
            } else {
                crate::texts::t(meta.lang, "non résolu")
            };
            let values = [
                ("cable", r.cable),
                ("from", r.from),
                ("to", r.to),
                ("type", r.cable_type),
                ("connector", r.connector),
                ("length", length),
                ("status", status.to_string()),
                ("notes", r.notes),
            ]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect();
            LabelRecord { values, copies }
        })
        .collect())
}
