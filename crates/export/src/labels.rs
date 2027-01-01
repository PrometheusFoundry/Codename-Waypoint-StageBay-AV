//! Cable label records from the takeoff rows (module Labels).
//!
//! Fields: `cable`, `from`, `to`, `type`, `connector`, `length`, `status`,
//! `notes`. `length` is the chosen stock length, else the required length.
//! An unresolved cable gets `length` = `?` and `status` = `non résolu`: a
//! label never carries a length the takeoff could not support.

use crate::{ExportError, ExportMeta, cable_rows};
use cablepath_app_dto::ProjectSnapshotDto;
use cablepath_labels::LabelRecord;

/// The fields a label template may use.
pub const LABEL_FIELDS: [&str; 10] = [
    "cable",
    "from",
    "to",
    "type",
    "connector",
    "length",
    "status",
    "notes",
    "department",
    "route_type",
];

/// The `{field}` names in a template line that are not known fields.
pub fn unknown_fields(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else { break };
        let key = &after[..close];
        if !LABEL_FIELDS.contains(&key) {
            out.push(key.to_string());
        }
        rest = &after[close + 1..];
    }
    out
}

/// One record per cable, in snapshot order, `copies` labels each.
pub fn label_records(
    snapshot: &ProjectSnapshotDto,
    meta: &ExportMeta,
    copies: u32,
) -> Result<Vec<LabelRecord>, ExportError> {
    Ok(cable_rows(snapshot, meta)?
        .into_iter()
        .zip(&snapshot.routes)
        .map(|(r, route)| {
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
                ("department", r.department),
                ("route_type", route.route_type.clone().unwrap_or_default()),
            ]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect();
            LabelRecord { values, copies }
        })
        .collect())
}
