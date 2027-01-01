//! Minimal hand-written PDF 1.4 writer (no PDF dependency).
//!
//! - US Letter landscape, built-in Helvetica and Helvetica-Bold (not
//!   embedded), `WinAnsiEncoding`.
//! - Text is encoded to WinAnsi (Windows-1252). A character that has no
//!   WinAnsi code becomes `?`. Tabs and line breaks become a space. Every
//!   byte outside printable ASCII is written as an octal escape `\ddd`, so
//!   the file itself stays 7-bit ASCII apart from the header comment.
//! - Cell text is truncated with `...` using the Helvetica AFM advance widths
//!   (Latin-1 accents use the base letter's width; any other supported
//!   character is assumed 1000/1000 em, which is wider than real, so the
//!   estimate is conservative). Text never runs into the next column.
//! - Content streams are uncompressed, there is no `/CreationDate` and no
//!   clock: the same input gives the same bytes.

use crate::texts::t;
use crate::{
    CableRow, ExportError, ExportMeta, approval_label, cable_rows, disposition_text, format_line,
    len_opt, len_text, object_text, severity_text, synthetic_label, validation_summary,
};
use cablepath_app_dto::ProjectSnapshotDto;

pub(crate) const PAGE_W: i32 = 792;
pub(crate) const PAGE_H: i32 = 612;
pub(crate) const MARGIN: i32 = 36;
const RIGHT: i32 = PAGE_W - MARGIN;
const RULE_Y: i32 = 538;
const TABLE_TOP: i32 = 526;
pub(crate) const BOTTOM: i32 = 48;
const ROW_H: i32 = 14;
const BODY: i32 = 8;
const MAX_UNRESOLVED_LINES: usize = 6;

// --- Helvetica AFM advance widths, codes 32..=126 (1/1000 em) ---

#[rustfmt::skip]
const HELV: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278,
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556,
    278, 278, 584, 584, 584, 556, 1015,
    667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667,
    778, 722, 667, 611, 722, 667, 944, 667, 667, 611,
    278, 278, 278, 469, 556, 333,
    556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556,
    556, 333, 500, 278, 556, 500, 722, 500, 500, 500,
    334, 260, 334, 584,
];

#[rustfmt::skip]
const HELV_BOLD: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278,
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556,
    333, 333, 584, 584, 584, 611, 975,
    722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833, 722, 778, 667,
    778, 722, 667, 611, 722, 667, 944, 667, 667, 611,
    333, 278, 333, 584, 556, 333,
    556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611, 611,
    611, 389, 556, 333, 611, 556, 778, 556, 556, 500,
    389, 280, 389, 584,
];

/// WinAnsi code (Windows-1252) of `c`, or `?`. Control characters (tab, line
/// breaks) become a space.
fn winansi(c: char) -> u8 {
    match c {
        '\u{20}'..='\u{7e}' => c as u8,
        '\u{a0}'..='\u{ff}' => c as u32 as u8,
        '\t' | '\n' | '\r' => b' ',
        '€' => 0x80,
        '‚' => 0x82,
        'ƒ' => 0x83,
        '„' => 0x84,
        '…' => 0x85,
        '†' => 0x86,
        '‡' => 0x87,
        'ˆ' => 0x88,
        '‰' => 0x89,
        'Š' => 0x8a,
        '‹' => 0x8b,
        'Œ' => 0x8c,
        'Ž' => 0x8e,
        '‘' => 0x91,
        '’' => 0x92,
        '“' => 0x93,
        '”' => 0x94,
        '•' => 0x95,
        '–' => 0x96,
        '—' => 0x97,
        '˜' => 0x98,
        '™' => 0x99,
        'š' => 0x9a,
        '›' => 0x9b,
        'œ' => 0x9c,
        'ž' => 0x9e,
        'Ÿ' => 0x9f,
        _ => b'?',
    }
}

/// ASCII base letter of a Latin-1 accented letter (same AFM width).
fn base_letter(b: u8) -> Option<u8> {
    Some(match b {
        0xc0..=0xc5 => b'A',
        0xc7 => b'C',
        0xc8..=0xcb => b'E',
        0xcc..=0xcf => b'I',
        0xd1 => b'N',
        0xd2..=0xd6 | 0xd8 => b'O',
        0xd9..=0xdc => b'U',
        0xdd => b'Y',
        0xe0..=0xe5 => b'a',
        0xe7 => b'c',
        0xe8..=0xeb => b'e',
        0xec..=0xef => b'i',
        0xf1 => b'n',
        0xf2..=0xf6 | 0xf8 => b'o',
        0xf9..=0xfc => b'u',
        0xfd | 0xff => b'y',
        _ => return None,
    })
}

/// Advance width of one WinAnsi byte, 1/1000 em.
fn byte_width(b: u8, bold: bool) -> u32 {
    let table = if bold { &HELV_BOLD } else { &HELV };
    match b {
        0x20..=0x7e => u32::from(table[usize::from(b - 32)]),
        0x92 => {
            if bold {
                278
            } else {
                222
            }
        }
        0x91 => {
            if bold {
                278
            } else {
                222
            }
        }
        0x93 | 0x94 => {
            if bold {
                500
            } else {
                333
            }
        }
        0x96 | 0x80 => 556,
        0x95 => 350,
        0xa0 => 278,
        0xab | 0xbb => 556,
        0xb0 => 400,
        0xb5 => {
            if bold {
                611
            } else {
                556
            }
        }
        0xb7 => 278,
        _ => match base_letter(b) {
            Some(base) => u32::from(table[usize::from(base - 32)]),
            None => 1000,
        },
    }
}

pub(crate) fn text_width(s: &str, bold: bool) -> u32 {
    s.chars().map(|c| byte_width(winansi(c), bold)).sum()
}

/// True when `s` at `size` pt fits in `limit` pt.
fn fits(s: &str, bold: bool, size: i32, limit: i32) -> bool {
    text_width(s, bold) * size as u32 <= limit as u32 * 1000
}

/// `s` shortened with `...` so that it fits `limit` pt (empty if even the
/// dots do not fit).
pub(crate) fn fit(s: &str, bold: bool, size: i32, limit: i32) -> String {
    if fits(s, bold, size, limit) {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    for n in (0..chars.len()).rev() {
        let cand: String = chars[..n].iter().collect::<String>() + "...";
        if fits(&cand, bold, size, limit) {
            return cand;
        }
    }
    String::new()
}

/// PDF literal string body: `\`, `(`, `)` escaped, everything outside
/// printable ASCII as `\ddd`.
pub(crate) fn escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        let b = winansi(c);
        match b {
            b'\\' | b'(' | b')' => {
                out.push('\\');
                out.push(b as char);
            }
            0x20..=0x7e => out.push(b as char),
            _ => out.push_str(&format!("\\{b:03o}")),
        }
    }
    out
}

struct Table {
    cols: Vec<(String, i32)>,
}

impl Table {
    fn x_of(&self, i: usize) -> i32 {
        MARGIN + self.cols[..i].iter().map(|c| c.1).sum::<i32>()
    }
}

struct Layout<'a> {
    meta: &'a ExportMeta,
    done: Vec<String>,
    cur: String,
    y: i32,
}

impl<'a> Layout<'a> {
    fn new(meta: &'a ExportMeta) -> Self {
        let mut l = Layout {
            meta,
            done: Vec::new(),
            cur: String::new(),
            y: TABLE_TOP,
        };
        l.header();
        l
    }

    fn text(&mut self, bold: bool, size: i32, x: i32, y: i32, s: &str) {
        let font = if bold { 2 } else { 1 };
        self.cur.push_str(&format!(
            "BT /F{font} {size} Tf {x} {y} Td ({}) Tj ET\n",
            escape(s)
        ));
    }

    fn right_text(&mut self, bold: bool, size: i32, y: i32, s: &str) {
        let w = (text_width(s, bold) * size as u32).div_ceil(1000) as i32;
        self.text(bold, size, RIGHT - w, y, s);
    }

    fn line(&mut self, y: i32, width: &str) {
        self.cur
            .push_str(&format!("{width} w {MARGIN} {y} m {RIGHT} {y} l S\n"));
    }

    /// Project, date and the draft / approved (and synthetic) labels.
    fn header(&mut self) {
        let name = fit(&self.meta.project_name, true, 14, 470);
        self.text(true, 14, MARGIN, 574, &name);
        let when = format!(
            "{} {}",
            t(self.meta.lang, "Généré le"),
            self.meta.generated_at
        );
        let when = fit(&when, false, 9, 470);
        self.text(false, 9, MARGIN, 560, &when);
        self.text(true, 10, MARGIN, 546, t(self.meta.lang, "Liste de câbles"));
        self.right_text(true, 28, 566, approval_label(self.meta));
        if self.meta.synthetic {
            self.right_text(true, 12, 550, synthetic_label(self.meta.lang));
        }
        self.line(RULE_Y, "1");
    }

    fn new_page(&mut self) {
        let page = std::mem::take(&mut self.cur);
        self.done.push(page);
        self.y = TABLE_TOP;
        self.header();
    }

    fn ensure_space(&mut self, h: i32, table: Option<&Table>) {
        if self.y - h < BOTTOM {
            self.new_page();
            if let Some(t) = table {
                self.table_header(t);
            }
        }
    }

    fn table_header(&mut self, t: &Table) {
        for (i, (name, w)) in t.cols.iter().enumerate() {
            let s = fit(name, true, BODY, w - 6);
            self.text(true, BODY, t.x_of(i) + 2, self.y - 10, &s);
        }
        self.y -= ROW_H;
        let y = self.y;
        self.line(y, "1");
    }

    fn row(&mut self, t: &Table, cells: &[String]) {
        self.ensure_space(ROW_H, Some(t));
        for (i, (_, w)) in t.cols.iter().enumerate() {
            let s = fit(&cells[i], false, BODY, w - 6);
            if !s.is_empty() {
                self.text(false, BODY, t.x_of(i) + 2, self.y - 10, &s);
            }
        }
        self.y -= ROW_H;
        let y = self.y;
        self.line(y, "0.25");
    }

    fn para(&mut self, bold: bool, size: i32, s: &str) {
        self.ensure_space(size + 5, None);
        let s = fit(s, bold, size, RIGHT - MARGIN);
        self.text(bold, size, MARGIN, self.y - size, &s);
        self.y -= size + 5;
    }
}

fn route_cells(r: &CableRow, drawings: bool, departments: bool) -> Vec<String> {
    let mut cells = vec![
        r.cable.clone(),
        r.from.clone(),
        r.to.clone(),
        r.cable_type.clone(),
        r.required_txt.clone(),
        r.stock_txt.clone(),
        r.status.to_string(),
        r.validation.to_string(),
    ];
    if drawings {
        cells.push(r.drawing.clone());
    }
    if departments {
        cells.push(r.department.clone());
    }
    cells
}

/// Greedy wrap of ids as `a, b, c` into lines no wider than the page body.
fn wrap_ids(ids: &[String]) -> Vec<String> {
    let limit = RIGHT - MARGIN;
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for id in ids {
        let id = fit(id, false, 9, limit);
        let cand = if cur.is_empty() {
            id.clone()
        } else {
            format!("{cur}, {id}")
        };
        if cur.is_empty() || fits(&cand, false, 9, limit) {
            cur = cand;
        } else {
            lines.push(std::mem::take(&mut cur));
            cur = id;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

fn build_pages(snapshot: &ProjectSnapshotDto, meta: &ExportMeta, rows: &[CableRow]) -> Vec<String> {
    let mut l = Layout::new(meta);
    let fmt = &meta.length_format;
    let u = fmt.unit_label();
    let lg = meta.lang;

    // A project with several drawings names each cable's one, in a last column.
    let drawings = crate::names_drawings(rows);
    let departments = crate::names_departments(rows);
    // Plan and Département columns narrow the others to keep one page width.
    let w = match (drawings, departments) {
        (false, false) => [80, 90, 90, 100, 100, 110, 70, 80, 0, 0],
        (true, false) => [70, 80, 80, 85, 85, 100, 65, 70, 85, 0],
        (false, true) => [70, 80, 80, 85, 85, 100, 65, 70, 0, 80],
        (true, true) => [62, 70, 70, 72, 72, 85, 58, 62, 70, 70],
    };
    let mut routes = Table {
        cols: vec![
            (t(lg, "Câble").to_string(), w[0]),
            (t(lg, "De").to_string(), w[1]),
            (t(lg, "À").to_string(), w[2]),
            (t(lg, "Type").to_string(), w[3]),
            (format!("{} ({u})", t(lg, "Requise")), w[4]),
            (format!("{} ({u})", t(lg, "Stock")), w[5]),
            (t(lg, "Statut").to_string(), w[6]),
            (t(lg, "Validation").to_string(), w[7]),
        ],
    };
    if drawings {
        routes.cols.push((t(lg, "Plan").to_string(), w[8]));
    }
    if departments {
        routes.cols.push((t(lg, "Département").to_string(), w[9]));
    }
    l.table_header(&routes);
    for r in rows {
        l.row(&routes, &route_cells(r, drawings, departments));
    }

    // Stock summary block.
    let s = &snapshot.summary;
    l.y -= 10;
    l.ensure_space(5 * ROW_H, None);
    l.para(true, 11, t(lg, "Résumé et stock"));
    l.para(
        false,
        9,
        &format!("{} : {}", t(lg, "Longueurs"), format_line(fmt, lg)),
    );
    l.para(
        false,
        9,
        &format!(
            "{}: {} ({}: {}, {}: {})",
            t(lg, "Câbles"),
            s.route_count,
            t(lg, "résolus"),
            s.resolved_count,
            t(lg, "non résolus"),
            s.unresolved_route_ids.len()
        ),
    );
    let total = match s.total_required_resolved_um {
        Some(um) => format!("{} ({um} µm)", len_text(um, fmt)),
        None => t(lg, "non calculée").to_string(),
    };
    l.para(
        false,
        9,
        &format!(
            "{}: {total}",
            t(lg, "Longueur requise totale (câbles résolus)")
        ),
    );
    if !s.unresolved_route_ids.is_empty() {
        l.para(true, 9, &format!("{}:", t(lg, "Câbles non résolus")));
        let lines = wrap_ids(&s.unresolved_route_ids);
        let shown = lines.len().min(MAX_UNRESOLVED_LINES);
        for line in &lines[..shown] {
            l.para(false, 9, line);
        }
        if lines.len() > shown {
            l.para(false, 9, t(lg, "... liste complète dans l'export XLSX"));
        }
    }
    l.y -= 6;
    if s.stock.is_empty() {
        l.para(false, 9, t(lg, "Aucun stock sélectionné."));
    } else {
        let stock = Table {
            cols: vec![
                (t(lg, "Révision catalogue").to_string(), 200),
                (format!("{} ({u})", t(lg, "Longueur")), 200),
                (t(lg, "Longueur (µm)").to_string(), 160),
                (t(lg, "Quantité").to_string(), 100),
            ],
        };
        l.ensure_space(3 * ROW_H, None);
        l.table_header(&stock);
        for line in &s.stock {
            l.row(
                &stock,
                &[
                    line.catalog_revision.clone(),
                    len_opt(Some(line.length_um), fmt),
                    line.length_um.to_string(),
                    line.count.to_string(),
                ],
            );
        }
    }

    // Validation report (spec §14): the project's issues when exporting,
    // errors first, with what the reviewer did.
    l.y -= 10;
    l.ensure_space(4 * ROW_H, None);
    l.para(true, 11, t(lg, "Rapport de validation"));
    l.para(
        false,
        9,
        &format!(
            "{} : {}",
            t(lg, "Validation"),
            validation_summary(&meta.validation, lg)
        ),
    );
    if meta.validation.is_empty() {
        l.para(false, 9, t(lg, "Aucun problème de validation."));
    } else {
        let report = Table {
            cols: vec![
                (t(lg, "Gravité").to_string(), 70),
                (t(lg, "Code").to_string(), 120),
                (t(lg, "Objet").to_string(), 100),
                (t(lg, "Message").to_string(), 250),
                (t(lg, "Disposition").to_string(), 180),
            ],
        };
        l.ensure_space(3 * ROW_H, None);
        l.table_header(&report);
        for i in &meta.validation {
            l.row(
                &report,
                &[
                    severity_text(i.severity, lg).to_string(),
                    i.code.clone(),
                    object_text(i, lg),
                    lg.msg(&i.message),
                    disposition_text(i, lg),
                ],
            );
        }
    }

    let last = std::mem::take(&mut l.cur);
    l.done.push(last);
    l.done
}

/// US Letter landscape PDF 1.4. See the module notes for encoding rules.
pub fn to_pdf(snapshot: &ProjectSnapshotDto, meta: &ExportMeta) -> Result<Vec<u8>, ExportError> {
    let rows = cable_rows(snapshot, meta)?;
    let mut pages = build_pages(snapshot, meta, &rows);
    let total = pages.len();
    for (i, p) in pages.iter_mut().enumerate() {
        let label = format!("{} {} / {}", t(meta.lang, "Page"), i + 1, total);
        let w = (text_width(&label, false) * 8).div_ceil(1000) as i32;
        p.push_str(&format!(
            "BT /F1 8 Tf {} 24 Td ({}) Tj ET\n",
            (PAGE_W - w) / 2,
            escape(&label)
        ));
    }

    Ok(assemble(&pages, PAGE_W, PAGE_H, &meta.project_name))
}

/// Wrap page content streams in a PDF 1.4 file (catalog, pages, two fonts, info).
pub(crate) fn assemble(pages: &[String], page_w: i32, page_h: i32, title: &str) -> Vec<u8> {
    let (w, h) = (f64::from(page_w), f64::from(page_h));
    assemble_with(pages, w, h, title, false, &[])
}

/// A picture for a page, as raw 8-bit RGB with an optional alpha mask.
pub(crate) struct PdfImage {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
    pub alpha: Option<Vec<u8>>,
}

fn image_object(width: u32, height: u32, space: &str, extra: &str, data: &[u8]) -> Vec<u8> {
    let mut o = format!(
        "<< /Type /XObject /Subtype /Image /Width {width} /Height {height} /ColorSpace /{space} \
         /BitsPerComponent 8{extra} /Length {} >>\nstream\n",
        data.len()
    )
    .into_bytes();
    o.extend_from_slice(data);
    o.extend_from_slice(b"\nendstream");
    o
}

/// [`assemble`] with what only some documents need: Courier (`/F3`, `/F4`) and pictures
/// (`/Im1`, `/Im2`, ... in the order given).
pub(crate) fn assemble_with(
    pages: &[String],
    page_w: f64,
    page_h: f64,
    title: &str,
    mono: bool,
    images: &[PdfImage],
) -> Vec<u8> {
    // Objects: 1 catalog, 2 pages, 3 F1, 4 F2, 5 info, then page/content pairs.
    let mut objs: Vec<Vec<u8>> = Vec::new();
    objs.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    // Objects after the fixed five: the Courier fonts, each picture (and its mask), the pages.
    let courier = if mono { 2 } else { 0 };
    let picture_objects: usize = images
        .iter()
        .map(|i| 1 + usize::from(i.alpha.is_some()))
        .sum();
    let first_page = 6 + courier + picture_objects;
    let kids = (0..pages.len())
        .map(|i| format!("{} 0 R", first_page + 2 * i))
        .collect::<Vec<_>>()
        .join(" ");
    objs.push(format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", pages.len()).into_bytes());
    for font in ["Helvetica", "Helvetica-Bold"] {
        objs.push(
            format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /{font} /Encoding /WinAnsiEncoding >>"
            )
            .into_bytes(),
        );
    }
    objs.push(format!("<< /Title ({}) /Producer (StageBay) >>", escape(title)).into_bytes());
    let mut fonts = "/F1 3 0 R /F2 4 0 R".to_string();
    if mono {
        for font in ["Courier", "Courier-Bold"] {
            objs.push(
                format!(
                    "<< /Type /Font /Subtype /Type1 /BaseFont /{font} /Encoding /WinAnsiEncoding >>"
                )
                .into_bytes(),
            );
        }
        fonts.push_str(" /F3 6 0 R /F4 7 0 R");
    }
    let mut xobjects = String::new();
    for (i, img) in images.iter().enumerate() {
        let id = objs.len() + 1;
        xobjects.push_str(&format!(" /Im{} {id} 0 R", i + 1));
        let mask = match &img.alpha {
            Some(_) => format!(" /SMask {} 0 R", id + 1),
            None => String::new(),
        };
        objs.push(image_object(
            img.width,
            img.height,
            "DeviceRGB",
            &mask,
            &img.rgb,
        ));
        if let Some(a) = &img.alpha {
            objs.push(image_object(img.width, img.height, "DeviceGray", "", a));
        }
    }
    let xobjects = if xobjects.is_empty() {
        xobjects
    } else {
        format!(" /XObject <<{xobjects} >>")
    };
    for (i, content) in pages.iter().enumerate() {
        objs.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {page_w} {page_h}] \
                 /Resources << /Font << {fonts} >>{xobjects} >> /Contents {} 0 R >>",
                first_page + 1 + 2 * i
            )
            .into_bytes(),
        );
        let mut s = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
        s.extend_from_slice(content.as_bytes());
        s.extend_from_slice(b"endstream");
        objs.push(s);
    }

    let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::with_capacity(objs.len());
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objs.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for off in &offsets {
        out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R /Info 5 0 R >>\nstartxref\n{xref}\n%%EOF",
            objs.len() + 1
        )
        .as_bytes(),
    );
    out
}

/// A PDF of cable labels on `sheet` (inches converted to points), one page per
/// sheet, starting at slot `start_slot`. Each label has three lines: the cable
/// in bold, `from > to`, then `length` and `type`. Text is cut with `...` to
/// the label width. Only the built-in fonts are used.
pub fn label_sheet_pdf(
    records: &[cablepath_labels::LabelRecord],
    sheet: &cablepath_labels::LabelSheet,
    start_slot: u32,
    title: &str,
) -> Vec<u8> {
    let lines = ["{cable}", "{from} > {to}", "{length}  {type}"].map(String::from);
    label_sheet_pdf_with(records, sheet, start_slot, title, &lines)
}

/// Label sheet with the project's three template lines (first line bold).
pub fn label_sheet_pdf_with(
    records: &[cablepath_labels::LabelRecord],
    sheet: &cablepath_labels::LabelSheet,
    start_slot: u32,
    title: &str,
    template: &[String; 3],
) -> Vec<u8> {
    let pt = |inches: f64| (inches * 72.0).round() as i32;
    let (pw, ph) = (pt(sheet.page_w), pt(sheet.page_h));
    let placed = cablepath_labels::layout(records, sheet, start_slot);
    let pages_n = placed.iter().map(|p| p.page + 1).max().unwrap_or(1) as usize;
    let mut pages = vec![String::new(); pages_n];
    let pad = 4;
    for pl in &placed {
        let rec = &records[pl.record];
        let lines = [
            (template[0].as_str(), true, 10),
            (template[1].as_str(), false, 8),
            (template[2].as_str(), false, 8),
        ];
        let (x, w, h) = (pt(pl.frame.x), pt(pl.frame.w), pt(pl.frame.h));
        let top = ph - pt(pl.frame.y);
        let mut y = top - pad - 10;
        for (tpl, bold, size) in lines {
            if y < top - h {
                break; // a short label (e.g. 5167) keeps only the lines that fit
            }
            let text = fit(&cablepath_labels::fill(tpl, rec), bold, size, w - 2 * pad);
            pages[pl.page as usize].push_str(&format!(
                "BT /F{} {size} Tf {} {y} Td ({}) Tj ET\n",
                if bold { 2 } else { 1 },
                x + pad,
                escape(&text)
            ));
            y -= size + 2;
        }
    }
    assemble(&pages, pw, ph, title)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_never_exceeds_the_limit_and_marks_truncation() {
        for limit in [0, 10, 24, 60, 94] {
            for s in [
                "",
                "abc",
                "WWWWWWWWWWWWWWWWWWWW",
                "\u{c9}l\u{e9}phant \u{e0} l'\u{e9}t\u{e9} ",
                "iiiiiiiiiiiiiiiiiiiiiiiiiiiii",
            ] {
                let out = fit(s, false, BODY, limit);
                assert!(fits(&out, false, BODY, limit), "{s:?} -> {out:?} @ {limit}");
                if out != s {
                    assert!(out.is_empty() || out.ends_with("..."), "{out:?}");
                }
            }
        }
        assert_eq!(fit("abc", false, BODY, 94), "abc");
    }

    #[test]
    fn winansi_maps_accents_and_replaces_the_rest() {
        assert_eq!(winansi('\u{e9}'), 0xe9);
        assert_eq!(winansi('\u{c0}'), 0xc0);
        assert_eq!(winansi('\u{e7}'), 0xe7);
        assert_eq!(winansi('\u{ea}'), 0xea);
        assert_eq!(winansi('\u{2019}'), 0x92);
        assert_eq!(winansi('\u{b5}'), 0xb5);
        assert_eq!(winansi('\u{2603}'), b'?');
        assert_eq!(winansi('\t'), b' ');
        assert_eq!(escape("\u{e9}(\\)"), "\\351\\(\\\\\\)");
    }

    #[test]
    fn afm_widths_match_known_helvetica_values() {
        // Helvetica: 'a' 556, 'W' 944, space 278, e-acute = e = 556.
        assert_eq!(byte_width(b'a', false), 556);
        assert_eq!(byte_width(b'W', false), 944);
        assert_eq!(byte_width(b' ', false), 278);
        assert_eq!(byte_width(0xe9, false), 556);
        assert_eq!(byte_width(b'W', true), 944);
    }
}
