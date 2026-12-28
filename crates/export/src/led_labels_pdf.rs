//! LED wall cable labels as a PDF, drawn from a label template: on a label sheet, or one label per
//! page. The same template rules as the on-screen preview (`cablepath_ledwall::label_svg`), with the
//! PDF's built-in fonts. Port of the layout of ledwalltool's `LabelRenderer` (MIT, Copyright (c)
//! 2026 Sam Anderson). Deterministic: no clock, the same input gives the same bytes.

use crate::led_pdf::plain;
use crate::pdf::{PdfImage, assemble_with, escape, text_width};
use cablepath_ledwall::labels::{
    self, LabelAlign, LabelColor, LabelElement, LabelRecord, LabelShape, LabelSheet, LabelTemplate,
};
use std::fmt::Write;

/// Points per micrometre.
const PT: f64 = 72.0 / 25_400.0;
/// One point in micrometres.
const PT_UM: f64 = 352.777_8;
/// Bezier handle length for a quarter circle.
const K: f64 = 0.552_284_8;

fn rgb(hex: &str) -> String {
    let v = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0);
    let ch = |shift: u32| f64::from((v >> shift) & 0xFF) / 255.0;
    format!("{:.3} {:.3} {:.3}", ch(16), ch(8), ch(0))
}

/// Pictures used by the document, each stored once.
#[derive(Default)]
struct Pictures {
    sources: Vec<Vec<u8>>,
    decoded: Vec<PdfImage>,
}

impl Pictures {
    /// The image's number (`/Im<n>`, from 1); `None` when it cannot be drawn.
    fn add(&mut self, bytes: &[u8]) -> Option<usize> {
        if let Some(i) = self.sources.iter().position(|s| s == bytes) {
            return Some(i + 1);
        }
        let img = decode(bytes)?;
        self.sources.push(bytes.to_vec());
        self.decoded.push(img);
        Some(self.sources.len())
    }
}

fn decode(bytes: &[u8]) -> Option<PdfImage> {
    labels::check_image(bytes).ok()?;
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = dec.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    buf.truncate(info.buffer_size());
    let (colors, has_alpha) = match info.color_type {
        png::ColorType::Grayscale => (1, false),
        png::ColorType::GrayscaleAlpha => (1, true),
        png::ColorType::Rgb => (3, false),
        png::ColorType::Rgba => (3, true),
        png::ColorType::Indexed => return None,
    };
    let (mut color, mut alpha) = (Vec::new(), Vec::new());
    for px in buf.chunks_exact(colors + usize::from(has_alpha)) {
        if colors == 1 {
            color.extend_from_slice(&[px[0]; 3]);
        } else {
            color.extend_from_slice(&px[..3]);
        }
        if has_alpha {
            alpha.push(px[colors]);
        }
    }
    Some(PdfImage {
        width: info.width,
        height: info.height,
        rgb: color,
        alpha: has_alpha.then_some(alpha),
    })
}

/// Path of a rectangle with rounded corners.
fn rounded(c: &mut String, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0);
    if r <= 0.0 {
        let _ = writeln!(c, "{x:.0} {y:.0} {w:.0} {h:.0} re");
        return;
    }
    let (x1, y1, k) = (x + w, y + h, r * (1.0 - K));
    let _ = writeln!(
        c,
        "{:.0} {y:.0} m {:.0} {y:.0} l {:.0} {y:.0} {x1:.0} {:.0} {x1:.0} {:.0} c {x1:.0} {:.0} l {x1:.0} {:.0} {:.0} {y1:.0} {:.0} {y1:.0} c {:.0} {y1:.0} l {:.0} {y1:.0} {x:.0} {:.0} {x:.0} {:.0} c {x:.0} {:.0} l {x:.0} {:.0} {:.0} {y:.0} {:.0} {y:.0} c h",
        x + r,
        x1 - r,
        x1 - k,
        y + k,
        y + r,
        y1 - r,
        y1 - k,
        x1 - k,
        x1 - r,
        x + r,
        x + k,
        y1 - k,
        y1 - r,
        y + r,
        y + k,
        x + k,
        x + r,
    );
}

fn ellipse(c: &mut String, cx: f64, cy: f64, rx: f64, ry: f64) {
    let (kx, ky) = (rx * K, ry * K);
    let (l, r, t, b) = (cx - rx, cx + rx, cy - ry, cy + ry);
    let _ = writeln!(
        c,
        "{r:.0} {cy:.0} m {r:.0} {:.0} {:.0} {b:.0} {cx:.0} {b:.0} c {:.0} {b:.0} {l:.0} {:.0} {l:.0} {cy:.0} c {l:.0} {:.0} {:.0} {t:.0} {cx:.0} {t:.0} c {:.0} {t:.0} {r:.0} {:.0} {r:.0} {cy:.0} c h",
        cy + ky,
        cx + kx,
        cx - kx,
        cy + ky,
        cy - ky,
        cx - kx,
        cx + kx,
        cy - ky,
    );
}

/// Image `n` fitted and centered in the element's box, aligned left, center or right.
fn picture(c: &mut String, pics: &Pictures, n: usize, e: &LabelElement) {
    let img = &pics.decoded[n - 1];
    let (iw, ih) = (f64::from(img.width), f64::from(img.height));
    let k = (e.w as f64 / iw).min(e.h as f64 / ih);
    let (w, h) = (iw * k, ih * k);
    let x = match e.align {
        LabelAlign::Left => e.x as f64,
        LabelAlign::Center => e.x as f64 + (e.w as f64 - w) / 2.0,
        LabelAlign::Right => e.x as f64 + e.w as f64 - w,
    };
    let y = e.y as f64 + (e.h as f64 - h) / 2.0;
    // The page is flipped, so the picture is flipped back.
    let _ = writeln!(c, "q {w:.0} 0 0 -{h:.0} {x:.0} {:.0} cm /Im{n} Do Q", y + h);
}

fn element(
    c: &mut String,
    pics: &mut Pictures,
    t: &LabelTemplate,
    i: usize,
    e: &LabelElement,
    r: &LabelRecord,
) {
    let (x, y, w, h) = (e.x as f64, e.y as f64, e.w as f64, e.h as f64);
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let fill = labels::color(&e.fill, r);
    let stroke = labels::color(&e.stroke, r);
    let sw = f64::from(e.stroke_cpt) / 100.0 * PT_UM;
    c.push_str("q\n");
    if e.rotation_mdeg != 0 {
        // Clockwise on the page (y points down here).
        let (s, co) = (f64::from(e.rotation_mdeg) / 1000.0).to_radians().sin_cos();
        let _ = writeln!(
            c,
            "{co:.6} {s:.6} {:.6} {co:.6} {:.1} {:.1} cm",
            -s,
            cx - co * cx + s * cy,
            cy - s * cx - co * cy
        );
    }
    match e.shape {
        LabelShape::Rect | LabelShape::Ellipse => {
            let op = match (fill.is_some(), stroke.is_some() && sw > 0.0) {
                (true, true) => "B",
                (true, false) => "f",
                (false, true) => "S",
                (false, false) => "",
            };
            if !op.is_empty() {
                if let Some(f) = &fill {
                    let _ = writeln!(c, "{} rg", rgb(f));
                }
                if let Some(s) = &stroke {
                    let _ = writeln!(c, "{} RG {sw:.0} w", rgb(s));
                }
                if e.shape == LabelShape::Rect {
                    rounded(c, x, y, w, h, e.radius as f64);
                } else {
                    ellipse(c, cx, cy, w / 2.0, h / 2.0);
                }
                let _ = writeln!(c, "{op}");
            }
        }
        LabelShape::Line => {
            if let Some(s) = stroke.or(fill) {
                let _ = writeln!(
                    c,
                    "{} RG {:.0} w {x:.0} {cy:.0} m {:.0} {cy:.0} l S",
                    rgb(&s),
                    sw.max(0.1 * PT_UM),
                    x + w
                );
            }
        }
        LabelShape::Image => match e.image.as_deref().and_then(|b| pics.add(b)) {
            Some(n) => picture(c, pics, n, e),
            None => {
                let d = 0.7 * PT_UM * 3.0;
                let _ = writeln!(
                    c,
                    "0.525 0.557 0.588 RG {:.0} w [{d:.0}] 0 d {x:.0} {y:.0} {w:.0} {h:.0} re S",
                    0.4 * PT_UM
                );
            }
        },
        LabelShape::Text | LabelShape::Logo => {
            let logo = e.shape == LabelShape::Logo;
            if logo && let Some(n) = r.logo.as_deref().and_then(|b| pics.add(b)) {
                picture(c, pics, n, e);
            } else {
                let source = if logo && e.text.is_empty() {
                    "{company}"
                } else {
                    &e.text
                };
                text(c, t, i, e, r, &plain(&labels::fill(source, r)));
            }
        }
    }
    c.push_str("Q\n");
}

fn text(c: &mut String, t: &LabelTemplate, i: usize, e: &LabelElement, r: &LabelRecord, s: &str) {
    if s.is_empty() {
        return;
    }
    let (cx, cy) = (e.x + e.w / 2, e.y + e.h / 2);
    let ink = match &e.text_color {
        LabelColor::Contrast => {
            Some(labels::contrast_on(&labels::backdrop(t, i, (cx, cy), r)).to_string())
        }
        other => labels::color(other, r),
    };
    let Some(ink) = ink else { return };
    // Width of the text per point of size: Courier is 0.6 em a character.
    let ems = if e.mono {
        0.6 * s.chars().count() as f64
    } else {
        f64::from(text_width(s, e.bold)) / 1000.0
    };
    let mut size = f64::from(e.font_dpt) / 10.0 * PT_UM;
    if e.shrink && ems > 0.0 {
        size = size.min(e.w as f64 / ems).min(e.h as f64 * 0.9);
    }
    let x = match e.align {
        LabelAlign::Left => e.x as f64,
        LabelAlign::Center => cx as f64 - ems * size / 2.0,
        LabelAlign::Right => (e.x + e.w) as f64 - ems * size,
    };
    let font = match (e.mono, e.bold) {
        (false, false) => 1,
        (false, true) => 2,
        (true, false) => 3,
        (true, true) => 4,
    };
    // Center the capitals (0.72 em high) on the box; the matrix turns the text upright.
    let _ = writeln!(
        c,
        "{} rg BT /F{font} {size:.0} Tf 1 0 0 -1 {x:.0} {:.0} Tm ({}) Tj ET",
        rgb(&ink),
        cy as f64 + 0.36 * size,
        escape(s)
    );
}

/// The labels of `records` drawn with `t`. With a sheet they fill its slots row by row; without
/// one, each label is a page of the template's size (label printers). A template that does not
/// match the slot's shape is scaled to fit and centered. No record gives one blank page.
pub fn led_labels_pdf(
    t: &LabelTemplate,
    records: &[LabelRecord],
    sheet: Option<&LabelSheet>,
    title: &str,
) -> Vec<u8> {
    let own = LabelSheet::single(t.width.max(1), t.height.max(1));
    let sheet = sheet.unwrap_or(&own);
    let per = sheet.per_sheet().max(1) as usize;
    let (page_w, page_h) = (sheet.page_w as f64 * PT, sheet.page_h as f64 * PT);
    // Whole points, so that sheet sizes print as the usual paper sizes.
    let (page_w, page_h) = (page_w.round(), page_h.round());
    let mut pics = Pictures::default();
    let mut pages: Vec<String> = Vec::new();
    for chunk in records.chunks(per) {
        let mut c = String::new();
        for (i, r) in chunk.iter().enumerate() {
            let (sx, sy, sw, sh) = sheet.frame(i as u32);
            let (tw, th) = (t.width.max(1) as f64, t.height.max(1) as f64);
            let z = (sw as f64 / tw).min(sh as f64 / th);
            let ox = (sx as f64 + (sw as f64 - tw * z) / 2.0) * PT;
            let oy = (sy as f64 + (sh as f64 - th * z) / 2.0) * PT;
            let k = z * PT;
            // Micrometres from the label's top-left, y down; clipped to the label.
            let _ = writeln!(
                c,
                "q {k:.8} 0 0 -{k:.8} {ox:.2} {:.2} cm\n0 0 {tw:.0} {th:.0} re W n",
                page_h - oy
            );
            if let Some(bg) = labels::color(&t.background, r) {
                let _ = writeln!(c, "{} rg 0 0 {tw:.0} {th:.0} re f", rgb(&bg));
            }
            for (n, e) in t.elements.iter().enumerate() {
                element(&mut c, &mut pics, t, n, e, r);
            }
            c.push_str("Q\n");
        }
        pages.push(c);
    }
    if pages.is_empty() {
        pages.push(String::new());
    }
    assemble_with(&pages, page_w, page_h, title, true, &pics.decoded)
}
