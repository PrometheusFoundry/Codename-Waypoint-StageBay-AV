//! JSON export of the takeoff (ADR-0022): one versioned document with every
//! cable, its exact calculation result (contributions, stock, findings,
//! engine and catalog versions) and the validation list. Lengths are exact
//! integer micrometres; a length the engine did not resolve is `null`, never
//! 0. Display formatting is left to the reader. Deterministic: keys are
//! sorted and the only clock is `generated_at`.

use crate::{ExportError, ExportMeta, cable_rows, five_lengths};
use cablepath_app_dto::ProjectSnapshotDto;
use serde_json::json;

/// Bump when a key is removed or changes meaning. Adding keys keeps the version.
pub const JSON_SCHEMA_VERSION: u32 = 1;

pub fn to_json(snapshot: &ProjectSnapshotDto, meta: &ExportMeta) -> Result<Vec<u8>, ExportError> {
    // Same input checks as the other formats (dates, routes vs results).
    cable_rows(snapshot, meta)?;
    let doc = json!({
        "schema": "stagebay.takeoff",
        "schema_version": JSON_SCHEMA_VERSION,
        "project": meta.project_name,
        "generated_at": meta.generated_at,
        "synthetic": meta.synthetic,
        "status": if meta.approved { "approved" } else { "draft" },
        "length_unit": "micrometre",
        "display_unit": meta.length_format.unit_label(),
        "summary": snapshot.summary,
        "cables": snapshot.routes,
        "results": snapshot.results,
        "five_lengths": snapshot
            .results
            .iter()
            .map(|r| {
                let f = five_lengths(r);
                json!({
                    "route_id": r.route_id,
                    "measured_um": f.measured_um,
                    "routing_allowance_um": f.allowance_um,
                    "slack_um": f.slack_um,
                    "required_um": f.required_um,
                    "standard_stock_um": f.stock_um,
                })
            })
            .collect::<Vec<_>>(),
        "validation": meta.validation,
    });
    let mut out =
        serde_json::to_vec_pretty(&doc).map_err(|e| ExportError::Xlsx(format!("JSON: {e}")))?;
    out.push(b'\n');
    Ok(out)
}
