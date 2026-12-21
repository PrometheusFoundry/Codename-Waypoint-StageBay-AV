//! XLSX and PDF rendering of a show-file [`Report`] (ADR-0010 phase 7).
//! The CSV writer lives next to the model in `cablepath-showfile`.
//!
//! Pure like the rest of the crate: no clock, no I/O. Every cell is written
//! as a string (never as a formula), so imported text cannot run in a
//! spreadsheet. An empty cell stays empty.

use crate::pdf::{BOTTOM, MARGIN, PAGE_H, PAGE_W, assemble, escape, fit, text_width};
use crate::{ExportError, check_generated_at};
use cablepath_showfile::report::{Report, Table};
use rust_xlsxwriter::{DocProperties, ExcelDateTime, Format, Workbook};

fn xe(e: rust_xlsxwriter::XlsxError) -> ExportError {
    ExportError::Xlsx(e.to_string())
}

/// Excel sheet names: at most 31 characters, none of `[]:*?/\`, unique.
fn sheet_name(title: &str, used: &mut Vec<String>) -> String {
    let base: String = title
        .chars()
        .map(|c| if "[]:*?/\\".contains(c) { '-' } else { c })
        .take(28)
        .collect();
    let base = if base.trim().is_empty() {
        "Sheet".to_string()
    } else {
        base
    };
    let mut name = base.clone();
    let mut n = 2;
    while used.iter().any(|u| u.eq_ignore_ascii_case(&name)) {
        name = format!("{base} {n}");
        n += 1;
    }
    used.push(name.clone());
    name
}

pub fn report_xlsx(r: &Report) -> Result<Vec<u8>, ExportError> {
    let (y, mo, d, h, mi, s) = check_generated_at(&r.generated_at)?;
    let created = ExcelDateTime::from_ymd(y, mo, d)
        .and_then(|dt| dt.and_hms(h, mi, s))
        .map_err(xe)?;
    let mut wb = Workbook::new();
    wb.set_properties(
        &DocProperties::new()
            .set_title(r.title.as_str())
            .set_creation_datetime(&created),
    );
    let bold = Format::new().set_bold();
    let mut used = Vec::new();

    let ws = wb.add_worksheet();
    ws.set_name(sheet_name("Info", &mut used)).map_err(xe)?;
    ws.write_string_with_format(0, 0, &r.title, &bold)
        .map_err(xe)?;
    ws.write_string(1, 0, &r.scope).map_err(xe)?;
    ws.write_string(2, 0, &r.generated_at).map_err(xe)?;
    ws.set_column_width(0, 60).map_err(xe)?;
    for (i, t) in r.tables.iter().enumerate() {
        ws.write_string(4 + i as u32, 0, format!("{} ({})", t.title, t.rows.len()))
            .map_err(xe)?;
    }

    for t in &r.tables {
        let ws = wb.add_worksheet();
        ws.set_name(sheet_name(&t.title, &mut used)).map_err(xe)?;
        for (c, h) in t.headers.iter().enumerate() {
            ws.write_string_with_format(0, c as u16, h, &bold)
                .map_err(xe)?;
            let widest = t
                .rows
                .iter()
                .map(|row| row[c].chars().count())
                .chain([h.chars().count()])
                .max()
                .unwrap_or(8);
            ws.set_column_width(c as u16, widest.clamp(8, 60) as f64)
                .map_err(xe)?;
        }
        for (i, row) in t.rows.iter().enumerate() {
            for (c, v) in row.iter().enumerate() {
                if !v.is_empty() {
                    ws.write_string(1 + i as u32, c as u16, v).map_err(xe)?;
                }
            }
        }
        ws.set_freeze_panes(1, 0).map_err(xe)?;
    }
    wb.save_to_buffer().map_err(xe)
}

const ROW_H: i32 = 14;
const BODY: i32 = 8;
const RIGHT: i32 = PAGE_W - MARGIN;
const TOP: i32 = 526;

struct Pdf {
    done: Vec<String>,
    cur: String,
    y: i32,
    head: [String; 3],
}

impl Pdf {
    fn new(r: &Report) -> Self {
        let mut p = Pdf {
            done: vec![],
            cur: String::new(),
            y: TOP,
            head: [r.title.clone(), r.scope.clone(), r.generated_at.clone()],
        };
        p.header();
        p
    }

    fn text(&mut self, bold: bool, size: i32, x: i32, y: i32, s: &str) {
        let f = if bold { 2 } else { 1 };
        self.cur.push_str(&format!(
            "BT /F{f} {size} Tf {x} {y} Td ({}) Tj ET\n",
            escape(s)
        ));
    }

    fn line(&mut self, y: i32, w: &str) {
        self.cur
            .push_str(&format!("{w} w {MARGIN} {y} m {RIGHT} {y} l S\n"));
    }

    fn header(&mut self) {
        let [a, b, c] = self.head.clone();
        let a = fit(&a, true, 14, RIGHT - MARGIN);
        self.text(true, 14, MARGIN, 574, &a);
        let bc = fit(&format!("{b} · {c}"), false, 9, RIGHT - MARGIN);
        self.text(false, 9, MARGIN, 560, &bc);
        self.line(546, "1");
        self.y = TOP;
    }

    fn page(&mut self) {
        let p = std::mem::take(&mut self.cur);
        self.done.push(p);
        self.header();
    }

    fn room(&mut self, h: i32) -> bool {
        if self.y - h < BOTTOM {
            self.page();
            return true;
        }
        false
    }

    fn table(&mut self, t: &Table) {
        self.room(ROW_H * 3);
        let title = fit(
            &format!("{} ({})", t.title, t.rows.len()),
            true,
            10,
            RIGHT - MARGIN,
        );
        self.text(true, 10, MARGIN, self.y - 10, &title);
        self.y -= ROW_H + 2;
        let widths = col_widths(t);
        self.head_row(t, &widths);
        for row in &t.rows {
            if self.room(ROW_H) {
                self.head_row(t, &widths);
            }
            self.cells(row, &widths, false);
            let y = self.y;
            self.line(y, "0.25");
        }
        self.y -= ROW_H;
    }

    fn head_row(&mut self, t: &Table, widths: &[i32]) {
        self.cells(&t.headers, widths, true);
        let y = self.y;
        self.line(y, "1");
    }

    fn cells(&mut self, cells: &[String], widths: &[i32], bold: bool) {
        let mut x = MARGIN;
        for (s, w) in cells.iter().zip(widths) {
            let s = fit(s, bold, BODY, w - 6);
            if !s.is_empty() {
                self.text(bold, BODY, x + 2, self.y - 10, &s);
            }
            x += w;
        }
        self.y -= ROW_H;
    }
}

/// Column widths in points, proportional to the widest content (headers
/// included), each at least 40 pt, summing to the printable width.
fn col_widths(t: &Table) -> Vec<i32> {
    let total = RIGHT - MARGIN;
    let want: Vec<u32> = (0..t.headers.len())
        .map(|c| {
            let w = t
                .rows
                .iter()
                .map(|r| text_width(&r[c], false))
                .chain([text_width(&t.headers[c], true)])
                .max()
                .unwrap_or(0);
            // 1/1000 em at BODY pt, plus padding; capped so one long column
            // cannot starve the others.
            (w * BODY as u32 / 1000 + 8).clamp(40, 260)
        })
        .collect();
    let sum: u32 = want.iter().sum();
    let mut out: Vec<i32> = want
        .iter()
        .map(|w| ((*w as i64 * total as i64) / sum.max(1) as i64) as i32)
        .collect();
    // Give the rounding remainder to the last column.
    let used: i32 = out.iter().sum();
    if let Some(l) = out.last_mut() {
        *l += total - used;
    }
    out
}

pub fn report_pdf(r: &Report) -> Result<Vec<u8>, ExportError> {
    check_generated_at(&r.generated_at)?;
    let mut p = Pdf::new(r);
    for t in &r.tables {
        p.table(t);
    }
    let last = std::mem::take(&mut p.cur);
    p.done.push(last);
    let total = p.done.len();
    for (i, pg) in p.done.iter_mut().enumerate() {
        let label = format!("{} / {}", i + 1, total);
        let w = (text_width(&label, false) * 8).div_ceil(1000) as i32;
        pg.push_str(&format!(
            "BT /F1 8 Tf {} 24 Td ({}) Tj ET\n",
            (PAGE_W - w) / 2,
            escape(&label)
        ));
    }
    let _ = PAGE_H;
    Ok(assemble(&p.done, PAGE_W, PAGE_H, &r.title))
}
