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
    // Leading blanks/NUL/newlines are skipped: spreadsheets still read the
    // formula behind them.
    if matches!(
        s.trim_start_matches([' ', '\0', '\n']).chars().next(),
        Some('=' | '+' | '-' | '@' | '\t' | '\r')
    ) || s.starts_with(['\0', '\n'])
    {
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

/// Reason text of a pull list line outside the applied inventory.
fn outside_text(reason: &str) -> &'static str {
    match reason {
        "no_inventory" => "HORS INVENTAIRE : aucun inventaire appliqué",
        "library" => "HORS INVENTAIRE : longueurs propres de la bibliothèque",
        "other_inventory" => "HORS INVENTAIRE : autre révision d'inventaire",
        "not_in_inventory" => "HORS INVENTAIRE : longueur absente de l'inventaire",
        _ => "HORS INVENTAIRE : autre catalogue",
    }
}

/// The pull list ("liste de sortie"): one row per inventory family and
/// length the takeoff uses, then one row per stock line outside the
/// inventory. Products of the same length are joined with ` | ` in the
/// product columns. Lengths are exact stock lengths in the project format,
/// with the exact µm beside them.
pub fn pull_list_to_csv(
    list: &cablepath_app_dto::PullListDto,
    meta: &ExportMeta,
) -> Result<Vec<u8>, ExportError> {
    crate::check_generated_at(&meta.generated_at)?;
    let fmt = &meta.length_format;
    let u = fmt.unit_label();
    let mut out = String::from(BOM);
    let header = [
        "Famille".to_string(),
        "Connecteur".into(),
        format!("Longueur ({u})"),
        "Longueur (µm)".into(),
        "Requis".into(),
        "Possédé".into(),
        "Manque".into(),
        "No produit".into(),
        "Produit".into(),
        "Statut".into(),
        "Révision catalogue".into(),
        "Règles".into(),
    ];
    push_record(
        &mut out,
        &header.iter().map(|h| Cell::Raw(h)).collect::<Vec<_>>(),
    );
    let inv_rev = list.inventory_revision.clone().unwrap_or_default();
    for l in &list.lines {
        let len = crate::len_text(l.length_um, fmt);
        let um = l.length_um.to_string();
        let needed = l.needed.to_string();
        let owned = l.owned.to_string();
        let short = l.shortfall.to_string();
        let ids = l
            .products
            .iter()
            .map(|p| p.product_id.as_str())
            .collect::<Vec<_>>()
            .join(" | ");
        let names = l
            .products
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>()
            .join(" | ");
        let status = if l.shortfall > 0 { "MANQUE" } else { "OK" };
        let rev = format!("{inv_rev}/{}", l.family);
        push_record(
            &mut out,
            &[
                Cell::Text(&l.family),
                Cell::Text(&l.connector),
                Cell::Raw(&len),
                Cell::Raw(&um),
                Cell::Raw(&needed),
                Cell::Raw(&owned),
                Cell::Raw(&short),
                Cell::Text(&ids),
                Cell::Text(&names),
                Cell::Raw(status),
                Cell::Text(&rev),
                Cell::Text(&list.rules_version),
            ],
        );
    }
    for o in &list.outside {
        let len = crate::len_text(o.length_um, fmt);
        let um = o.length_um.to_string();
        let count = o.count.to_string();
        push_record(
            &mut out,
            &[
                Cell::Raw(""),
                Cell::Raw(""),
                Cell::Raw(&len),
                Cell::Raw(&um),
                Cell::Raw(&count),
                Cell::Raw(""),
                Cell::Raw(""),
                Cell::Raw(""),
                Cell::Raw(""),
                Cell::Raw(outside_text(&o.reason)),
                Cell::Text(&o.catalog_revision),
                Cell::Text(&list.rules_version),
            ],
        );
    }
    Ok(out.into_bytes())
}
