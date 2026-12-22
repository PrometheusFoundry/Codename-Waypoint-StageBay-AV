//! SVG preview of a label template filled with one record. Pure text output; every field value
//! is XML-escaped. The viewBox is in micrometres, the template's own unit.

use crate::labels::{
    LabelAlign, LabelColor, LabelElement, LabelRecord, LabelShape, LabelTemplate, backdrop, color,
    contrast_on, fill,
};
use std::fmt::Write;

/// One point in micrometres.
const PT_UM: f64 = 352.777_8;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn hex(c: &LabelColor, r: &LabelRecord) -> String {
    color(c, r).map_or("none".into(), |h| format!("#{}", h.trim_start_matches('#')))
}

fn element(out: &mut String, t: &LabelTemplate, i: usize, e: &LabelElement, r: &LabelRecord) {
    let cx = e.x + e.w / 2;
    let cy = e.y + e.h / 2;
    let rot = if e.rotation_mdeg == 0 {
        String::new()
    } else {
        format!(
            " transform=\"rotate({} {} {})\"",
            f64::from(e.rotation_mdeg) / 1000.0,
            cx,
            cy
        )
    };
    let sw = f64::from(e.stroke_cpt) / 100.0 * PT_UM;
    match e.shape {
        LabelShape::Rect | LabelShape::Ellipse => {
            let (f, s) = (hex(&e.fill, r), hex(&e.stroke, r));
            if e.shape == LabelShape::Rect {
                let _ = write!(
                    out,
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"{f}\" stroke=\"{s}\" stroke-width=\"{sw:.0}\"{rot}/>",
                    e.x, e.y, e.w, e.h, e.radius
                );
            } else {
                let _ = write!(
                    out,
                    "<ellipse cx=\"{cx}\" cy=\"{cy}\" rx=\"{}\" ry=\"{}\" fill=\"{f}\" stroke=\"{s}\" stroke-width=\"{sw:.0}\"{rot}/>",
                    e.w / 2,
                    e.h / 2
                );
            }
        }
        LabelShape::Line => {
            let _ = write!(
                out,
                "<line x1=\"{}\" y1=\"{cy}\" x2=\"{}\" y2=\"{cy}\" stroke=\"{}\" stroke-width=\"{sw:.0}\"{rot}/>",
                e.x,
                e.x + e.w,
                hex(&e.stroke, r)
            );
        }
        LabelShape::Text | LabelShape::Logo => {
            let text = if e.shape == LabelShape::Logo {
                String::new()
            } else {
                fill(&e.text, r)
            };
            if text.is_empty() {
                return;
            }
            let ink = match &e.text_color {
                LabelColor::Contrast => {
                    format!("#{}", contrast_on(&backdrop(t, i, (cx, cy), r)))
                }
                c => hex(c, r),
            };
            let mut size = f64::from(e.font_dpt) / 10.0 * PT_UM;
            if e.shrink {
                // Width per glyph is about 0.6 em (0.62 monospace); shrink until the text fits.
                let per = if e.mono { 0.62 } else { 0.6 };
                let n = text.chars().count().max(1) as f64;
                size = size.min(e.w as f64 / (n * per)).min(e.h as f64 * 0.9);
            }
            let (anchor, x) = match e.align {
                LabelAlign::Left => ("start", e.x),
                LabelAlign::Center => ("middle", cx),
                LabelAlign::Right => ("end", e.x + e.w),
            };
            let _ = write!(
                out,
                "<text x=\"{x}\" y=\"{cy}\" font-size=\"{size:.0}\" text-anchor=\"{anchor}\" dominant-baseline=\"central\" font-family=\"{}\" font-weight=\"{}\" fill=\"{ink}\"{rot}>{}</text>",
                if e.mono { "monospace" } else { "sans-serif" },
                if e.bold { "bold" } else { "normal" },
                esc(&text)
            );
        }
        // Raster images are not drawn in the preview.
        LabelShape::Image => {}
    }
}

/// The template as an SVG document filled with `r`.
pub fn label_svg(t: &LabelTemplate, r: &LabelRecord) -> String {
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\" width=\"{}\" class=\"led-label\" role=\"img\">",
        t.width,
        t.height,
        // A fixed screen width; the aspect ratio comes from the viewBox.
        320
    );
    let _ = write!(
        out,
        "<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"{}\" stroke=\"#868e96\" stroke-width=\"{:.0}\"/>",
        t.width,
        t.height,
        match hex(&t.background, r).as_str() {
            "none" => "#ffffff".to_string(),
            h => h.to_string(),
        },
        0.5 * PT_UM
    );
    for (i, e) in t.elements.iter().enumerate() {
        element(&mut out, t, i, e, r);
    }
    out.push_str("</svg>");
    out
}
