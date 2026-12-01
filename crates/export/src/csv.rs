//! CSV export: UTF-8 with BOM (so Excel on Windows shows accents), CRLF line
//! endings, RFC 4180 quoting.
//!
//! Formula-injection guard: any TEXT cell (names, ids, types, messages) whose
//! first character is `=`, `+`, `-`, `@`, TAB or CR gets a leading `'` so a
//! spreadsheet never evaluates it. Computed length cells (display text and
//! integer micrometres) are never prefixed.

use crate::{CableRow, ExportError, ExportMeta, cable_rows, headers, status_text};
use cablepath_app_dto::ProjectSnapshotDto;

const BOM: &str = "\u{feff}";

/// A cell: `Text` is guarded against formula injection, `Raw` is not.
enum Cell<'a> {
    Text(&'a str),
    Raw(&'a str),
}

fn guard(s: &str) -> String {
    if matches!(s.chars().next(), Some('=' | '+' | '-' | '@' | '\t' | '\r')) {
        format!("'{s}")
    } else {
        s.to_string()
    }
}

fn quote(s: &str) -> String {
    if s.contains([',', '"', '\r', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn push_record(out: &mut String, cells: &[Cell<'_>]) {
    let line = cells
        .iter()
        .map(|c| match c {
            Cell::Text(s) => quote(&guard(s)),
            Cell::Raw(s) => quote(s),
        })
        .collect::<Vec<_>>()
        .join(",");
    out.push_str(&line);
    out.push_str("\r\n");
}

fn um_text(v: Option<i64>) -> String {
    v.map(|n| n.to_string()).unwrap_or_default()
}

fn row_cells<'a>(r: &'a CableRow, um: &'a [String; 3]) -> Vec<Cell<'a>> {
    vec![
        Cell::Text(&r.cable),
        Cell::Text(&r.from),
        Cell::Text(&r.to),
        Cell::Text(&r.cable_type),
        Cell::Text(&r.connector),
        Cell::Raw(&r.measured_txt),
        Cell::Raw(&r.required_txt),
        Cell::Raw(&r.stock_txt),
        Cell::Raw(&um[0]),
        Cell::Raw(&um[1]),
        Cell::Raw(&um[2]),
        Cell::Text(&r.revision),
        Cell::Raw(status_text(r.resolved)),
        Cell::Text(&r.unmeasured),
        Cell::Text(&r.findings),
        Cell::Text(&r.engine),
        Cell::Text(&r.notes),
        Cell::Text(&r.sheet_length),
        Cell::Raw(r.validation),
        Cell::Text(&r.validation_issues),
    ]
}

/// One row per route, in snapshot order. Unresolved lengths are empty cells.
pub fn to_csv(snapshot: &ProjectSnapshotDto, meta: &ExportMeta) -> Result<Vec<u8>, ExportError> {
    let rows = cable_rows(snapshot, meta)?;
    let mut out = String::from(BOM);
    let names = headers(&meta.length_format);
    let header: Vec<Cell<'_>> = names.iter().map(|h| Cell::Raw(h)).collect();
    push_record(&mut out, &header);
    for r in &rows {
        let um = [
            um_text(r.measured_um),
            um_text(r.required_um),
            um_text(r.stock_um),
        ];
        push_record(&mut out, &row_cells(r, &um));
    }
    Ok(out.into_bytes())
}
