//! XLSX export with `rust_xlsxwriter` (pure Rust, offline).
//!
//! Byte-deterministic: the workbook creation time is `meta.generated_at`
//! (never the clock). Strings are written as plain strings (never formulas),
//! so Excel does not evaluate them. Lengths are written as numbers (exact
//! integer micrometres; a value above 2^53 would not be exact as a number and
//! is written as text instead) next to the feet-inches text.

use crate::texts::t;
use crate::{
    CableRow, ExportError, ExportMeta, approval_label, cable_rows, check_generated_at,
    disposition_text, format_line, headers, len_opt, len_text, object_text, severity_text,
    source_parts, synthetic_label, validation_summary,
};
use cablepath_app_dto::ProjectSnapshotDto;
use cablepath_app_dto::i18n_msg::ExportLang;
use cablepath_app_dto::units::measure::LengthFormat;
use rust_xlsxwriter::{DocProperties, ExcelDateTime, Format, Workbook, Worksheet, XlsxError};
use std::collections::BTreeSet;

const MAX_EXACT: u64 = 1 << 53;

fn xe(e: XlsxError) -> ExportError {
    ExportError::Xlsx(e.to_string())
}

fn write_um(ws: &mut Worksheet, row: u32, col: u16, v: Option<i64>) -> Result<(), ExportError> {
    match v {
        None => {}
        Some(n) if n.unsigned_abs() <= MAX_EXACT => {
            ws.write_number(row, col, n as f64).map_err(xe)?;
        }
        Some(n) => {
            ws.write_string(row, col, n.to_string()).map_err(xe)?;
        }
    }
    Ok(())
}

fn write_text(ws: &mut Worksheet, row: u32, col: u16, s: &str) -> Result<(), ExportError> {
    if !s.is_empty() {
        ws.write_string(row, col, s).map_err(xe)?;
    }
    Ok(())
}

fn header_row(
    ws: &mut Worksheet,
    headers: &[&str],
    widths: &[f64],
    bold: &Format,
) -> Result<(), ExportError> {
    for (c, h) in headers.iter().enumerate() {
        ws.write_string_with_format(0, c as u16, *h, bold)
            .map_err(xe)?;
        ws.set_column_width(c as u16, widths[c]).map_err(xe)?;
    }
    ws.set_freeze_panes(1, 0).map_err(xe)?;
    ws.autofilter(0, 0, 0, headers.len() as u16 - 1)
        .map_err(xe)?;
    Ok(())
}

fn cable_sheet(
    ws: &mut Worksheet,
    rows: &[CableRow],
    fmt: &LengthFormat,
    bold: &Format,
    l: ExportLang,
) -> Result<(), ExportError> {
    ws.set_name(t(l, "Liste de câbles")).map_err(xe)?;
    let widths = [
        14.0, 14.0, 14.0, 18.0, 14.0, 22.0, 22.0, 20.0, 18.0, 18.0, 16.0, 18.0, 12.0, 20.0, 50.0,
        14.0, 30.0, 18.0, 16.0, 60.0, 28.0, 18.0,
    ];
    let drawings = crate::names_drawings(rows);
    let departments = crate::names_departments(rows);
    let names = headers(fmt, l, drawings, departments);
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    header_row(ws, &names, &widths, bold)?;
    for (i, r) in rows.iter().enumerate() {
        let row = i as u32 + 1;
        write_text(ws, row, 0, &r.cable)?;
        write_text(ws, row, 1, &r.from)?;
        write_text(ws, row, 2, &r.to)?;
        write_text(ws, row, 3, &r.cable_type)?;
        write_text(ws, row, 4, &r.connector)?;
        write_text(ws, row, 5, &r.measured_txt)?;
        write_text(ws, row, 6, &r.required_txt)?;
        write_text(ws, row, 7, &r.stock_txt)?;
        write_um(ws, row, 8, r.measured_um)?;
        write_um(ws, row, 9, r.required_um)?;
        write_um(ws, row, 10, r.stock_um)?;
        write_text(ws, row, 11, &r.revision)?;
        write_text(ws, row, 12, r.status)?;
        write_text(ws, row, 13, &r.unmeasured)?;
        write_text(ws, row, 14, &r.findings)?;
        write_text(ws, row, 15, &r.engine)?;
        write_text(ws, row, 16, &r.notes)?;
        write_text(ws, row, 17, &r.sheet_length)?;
        write_text(ws, row, 18, r.validation)?;
        write_text(ws, row, 19, &r.validation_issues)?;
        if drawings {
            write_text(ws, row, 20, &r.drawing)?;
        }
        if departments {
            write_text(ws, row, if drawings { 21 } else { 20 }, &r.department)?;
        }
    }
    // The autofilter must span the data rows.
    if !rows.is_empty() {
        ws.autofilter(0, 0, rows.len() as u32, names.len() as u16 - 1)
            .map_err(xe)?;
    }
    Ok(())
}

fn detail_sheet(
    ws: &mut Worksheet,
    snapshot: &ProjectSnapshotDto,
    fmt: &LengthFormat,
    bold: &Format,
    l: ExportLang,
) -> Result<(), ExportError> {
    ws.set_name(t(l, "Détail des parcours")).map_err(xe)?;
    let len_header = format!("{} ({})", t(l, "Longueur"), fmt.unit_label());
    let headers = [
        t(l, "Câble"),
        t(l, "Ordre"),
        t(l, "Libellé"),
        t(l, "Source (type)"),
        t(l, "Source (identifiant)"),
        t(l, "Source (détail)"),
        len_header.as_str(),
        t(l, "Longueur (µm)"),
    ];
    header_row(
        ws,
        &headers,
        &[14.0, 8.0, 30.0, 14.0, 20.0, 34.0, 20.0, 16.0],
        bold,
    )?;
    let mut row = 1u32;
    for (route, r) in snapshot.routes.iter().zip(&snapshot.results) {
        for (order, c) in r.contributions.iter().enumerate() {
            let (kind, id, detail) = source_parts(&c.source, l);
            write_text(ws, row, 0, &route.route_id)?;
            ws.write_number(row, 1, (order + 1) as f64).map_err(xe)?;
            write_text(ws, row, 2, &c.label)?;
            write_text(ws, row, 3, kind)?;
            write_text(ws, row, 4, &id)?;
            write_text(ws, row, 5, &detail)?;
            write_text(ws, row, 6, &len_text(c.length_um, fmt))?;
            write_um(ws, row, 7, Some(c.length_um))?;
            row += 1;
        }
    }
    if row > 1 {
        ws.autofilter(0, 0, row - 1, headers.len() as u16 - 1)
            .map_err(xe)?;
    }
    Ok(())
}

/// The project's validation when exporting (spec §12, §14): one row per
/// issue, errors first, with the suggested correction and what the reviewer
/// did (accepted warnings name who, when and why).
fn validation_sheet(
    ws: &mut Worksheet,
    meta: &ExportMeta,
    bold: &Format,
) -> Result<(), ExportError> {
    let l = meta.lang;
    ws.set_name(t(l, "Validation")).map_err(xe)?;
    let headers = [
        t(l, "Sévérité"),
        t(l, "Code"),
        t(l, "Objet"),
        t(l, "Message"),
        t(l, "Correction"),
        t(l, "Disposition"),
    ];
    header_row(ws, &headers, &[14.0, 24.0, 22.0, 60.0, 50.0, 50.0], bold)?;
    let mut row = 1u32;
    for i in &meta.validation {
        write_text(ws, row, 0, severity_text(i.severity, l))?;
        write_text(ws, row, 1, &i.code)?;
        write_text(ws, row, 2, &object_text(i, l))?;
        write_text(ws, row, 3, &l.msg(&i.message))?;
        write_text(ws, row, 4, &l.msg(&i.action))?;
        write_text(ws, row, 5, &disposition_text(i, l))?;
        row += 1;
    }
    if row > 1 {
        ws.autofilter(0, 0, row - 1, headers.len() as u16 - 1)
            .map_err(xe)?;
    } else {
        write_text(ws, 1, 0, t(l, "Aucun problème de validation."))?;
    }
    Ok(())
}

/// The engine's findings per cable (calculation evidence).
fn findings_sheet(
    ws: &mut Worksheet,
    snapshot: &ProjectSnapshotDto,
    bold: &Format,
    l: ExportLang,
) -> Result<(), ExportError> {
    ws.set_name(t(l, "Constats du moteur")).map_err(xe)?;
    let headers = [
        t(l, "Câble"),
        t(l, "Sévérité"),
        t(l, "Code"),
        t(l, "Sujet"),
        t(l, "Message"),
    ];
    header_row(ws, &headers, &[14.0, 14.0, 24.0, 24.0, 80.0], bold)?;
    let mut row = 1u32;
    for (route, r) in snapshot.routes.iter().zip(&snapshot.results) {
        for f in &r.findings {
            write_text(ws, row, 0, &route.route_id)?;
            write_text(ws, row, 1, severity_text(f.severity, l))?;
            write_text(ws, row, 2, &f.code)?;
            write_text(ws, row, 3, &f.subject)?;
            write_text(ws, row, 4, &f.message)?;
            row += 1;
        }
    }
    if row > 1 {
        ws.autofilter(0, 0, row - 1, headers.len() as u16 - 1)
            .map_err(xe)?;
    }
    Ok(())
}

fn stock_sheet(
    ws: &mut Worksheet,
    snapshot: &ProjectSnapshotDto,
    fmt: &LengthFormat,
    bold: &Format,
    l: ExportLang,
) -> Result<(), ExportError> {
    ws.set_name(t(l, "Stock")).map_err(xe)?;
    let s = &snapshot.summary;
    let len_header = format!("{} ({})", t(l, "Longueur"), fmt.unit_label());
    let headers = [
        t(l, "Révision catalogue"),
        len_header.as_str(),
        t(l, "Longueur (µm)"),
        t(l, "Quantité"),
    ];
    header_row(ws, &headers, &[22.0, 22.0, 18.0, 12.0], bold)?;
    let mut row = 1u32;
    for l in &s.stock {
        write_text(ws, row, 0, &l.catalog_revision)?;
        write_text(ws, row, 1, &len_text(l.length_um, fmt))?;
        write_um(ws, row, 2, Some(l.length_um))?;
        ws.write_number(row, 3, f64::from(l.count)).map_err(xe)?;
        row += 1;
    }
    row += 1;
    ws.write_string_with_format(
        row,
        0,
        t(l, "Longueur requise totale (câbles résolus)"),
        bold,
    )
    .map_err(xe)?;
    write_text(ws, row, 1, &len_opt(s.total_required_resolved_um, fmt))?;
    write_um(ws, row, 2, s.total_required_resolved_um)?;
    row += 1;
    ws.write_string_with_format(row, 0, t(l, "Câbles résolus"), bold)
        .map_err(xe)?;
    ws.write_number(row, 1, f64::from(s.resolved_count))
        .map_err(xe)?;
    row += 1;
    ws.write_string_with_format(row, 0, t(l, "Câbles au total"), bold)
        .map_err(xe)?;
    ws.write_number(row, 1, f64::from(s.route_count))
        .map_err(xe)?;
    row += 2;
    ws.write_string_with_format(row, 0, t(l, "Câbles non résolus"), bold)
        .map_err(xe)?;
    row += 1;
    for id in &s.unresolved_route_ids {
        write_text(ws, row, 0, id)?;
        row += 1;
    }
    Ok(())
}

/// One row per cable: the five lengths side by side, in the display format
/// and in exact micrometres. An unresolved cable has empty cells.
fn five_lengths_sheet(
    ws: &mut Worksheet,
    snapshot: &ProjectSnapshotDto,
    fmt: &LengthFormat,
    bold: &Format,
    l: ExportLang,
) -> Result<(), ExportError> {
    ws.set_name(t(l, "Cinq longueurs")).map_err(xe)?;
    let u = fmt.unit_label();
    let names = [
        t(l, "Parcours mesuré"),
        t(l, "Majoration de parcours"),
        t(l, "Mou"),
        t(l, "Longueur requise"),
        t(l, "Stock standard"),
    ];
    let mut headers: Vec<String> = vec![t(l, "Câble").into()];
    headers.extend(names.iter().map(|n| format!("{n} ({u})")));
    headers.extend(names.iter().map(|n| format!("{n} (µm)")));
    let hs: Vec<&str> = headers.iter().map(String::as_str).collect();
    let mut widths = vec![14.0];
    widths.extend([20.0; 5]);
    widths.extend([16.0; 5]);
    header_row(ws, &hs, &widths, bold)?;
    for (i, (route, r)) in snapshot.routes.iter().zip(&snapshot.results).enumerate() {
        let row = i as u32 + 1;
        let f = crate::five_lengths(r);
        let vals = [
            f.measured_um,
            f.allowance_um,
            f.slack_um,
            f.required_um,
            f.stock_um,
        ];
        write_text(ws, row, 0, &route.route_id)?;
        for (k, v) in vals.iter().enumerate() {
            if let Some(um) = v {
                write_text(ws, row, 1 + k as u16, &len_text(*um, fmt))?;
            }
            write_um(ws, row, 6 + k as u16, *v)?;
        }
    }
    Ok(())
}

fn info_sheet(
    ws: &mut Worksheet,
    snapshot: &ProjectSnapshotDto,
    meta: &ExportMeta,
    bold: &Format,
) -> Result<(), ExportError> {
    let l = meta.lang;
    ws.set_name(t(l, "Info")).map_err(xe)?;
    ws.set_column_width(0, 24.0).map_err(xe)?;
    ws.set_column_width(1, 60.0).map_err(xe)?;
    let engines: BTreeSet<&str> = snapshot
        .results
        .iter()
        .map(|r| r.engine_version.as_str())
        .collect();
    let revisions: BTreeSet<&str> = snapshot
        .summary
        .stock
        .iter()
        .map(|l| l.catalog_revision.as_str())
        .collect();
    let mut lines: Vec<(&str, String)> = vec![
        (t(l, "Projet"), meta.project_name.clone()),
        (t(l, "Généré le"), meta.generated_at.clone()),
        (t(l, "Longueurs"), format_line(&meta.length_format, l)),
        (
            t(l, "Moteur de calcul"),
            engines.into_iter().collect::<Vec<_>>().join(", "),
        ),
        (
            t(l, "Révision(s) catalogue"),
            revisions.into_iter().collect::<Vec<_>>().join(", "),
        ),
        (t(l, "Statut"), approval_label(meta).to_string()),
        (t(l, "Validation"), validation_summary(&meta.validation, l)),
    ];
    if meta.synthetic {
        lines.push((t(l, "Données"), synthetic_label(l).to_string()));
    }
    lines.push((
        t(l, "Arrondi"),
        t(l, "ft-in arrondi au 1/16 po supérieur; les µm sont exacts").to_string(),
    ));
    for (i, (k, v)) in lines.iter().enumerate() {
        ws.write_string_with_format(i as u32, 0, *k, bold)
            .map_err(xe)?;
        write_text(ws, i as u32, 1, v)?;
    }
    Ok(())
}

/// Six sheets: `Liste de câbles`, `Détail des parcours`, `Validation`
/// (the project's validation), `Constats du moteur`, `Stock`, `Info`.
pub fn to_xlsx(snapshot: &ProjectSnapshotDto, meta: &ExportMeta) -> Result<Vec<u8>, ExportError> {
    let rows = cable_rows(snapshot, meta)?;
    let (y, mo, d, h, mi, s) = check_generated_at(&meta.generated_at)?;
    let created = ExcelDateTime::from_ymd(y, mo, d)
        .and_then(|dt| dt.and_hms(h, mi, s))
        .map_err(xe)?;
    let mut wb = Workbook::new();
    wb.set_properties(
        &DocProperties::new()
            .set_title(meta.project_name.as_str())
            .set_creation_datetime(&created),
    );
    let bold = Format::new().set_bold();
    let fmt = &meta.length_format;
    cable_sheet(wb.add_worksheet(), &rows, fmt, &bold, meta.lang)?;
    detail_sheet(wb.add_worksheet(), snapshot, fmt, &bold, meta.lang)?;
    validation_sheet(wb.add_worksheet(), meta, &bold)?;
    findings_sheet(wb.add_worksheet(), snapshot, &bold, meta.lang)?;
    stock_sheet(wb.add_worksheet(), snapshot, fmt, &bold, meta.lang)?;
    info_sheet(wb.add_worksheet(), snapshot, meta, &bold)?;
    five_lengths_sheet(wb.add_worksheet(), snapshot, fmt, &bold, meta.lang)?;
    wb.save_to_buffer().map_err(xe)
}
