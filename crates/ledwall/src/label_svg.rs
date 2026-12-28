//! SVG preview of a label template filled with one record. Pure text output; every field value
//! is XML-escaped. The viewBox is in micrometres, the template's own unit.

use crate::labels::{
    LabelAlign, LabelColor, LabelElement, LabelRecord, LabelShape, LabelTemplate, backdrop,
    check_image, color, contrast_on, fill,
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

fn base64(data: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = c
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= c.len() {
                s.push(char::from(ABC[(n >> (18 - 6 * i)) as usize & 63]));
            } else {
                s.push('=');
            }
        }
    }
    s
}

/// A PNG fitted and centered in the element's box, aligned left, center or right.
fn picture(out: &mut String, e: &LabelElement, png: &[u8], rot: &str) {
    let fit = match e.align {
        LabelAlign::Left => "xMinYMid meet",
        LabelAlign::Center => "xMidYMid meet",
        LabelAlign::Right => "xMaxYMid meet",
    };
    let _ = write!(
        out,
        "<image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" preserveAspectRatio=\"{fit}\" href=\"data:image/png;base64,{}\"{rot}/>",
        e.x,
        e.y,
        e.w,
        e.h,
        base64(png)
    );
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
            let logo = e.shape == LabelShape::Logo;
            if logo
                && let Some(png) = r.logo.as_deref()
                && check_image(png).is_ok()
            {
                picture(out, e, png, &rot);
                return;
            }
            // Without a logo, a logo element prints its own text or the company name.
            let text = if logo && e.text.is_empty() {
                fill("{company}", r)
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
        LabelShape::Image => match e.image.as_deref().filter(|p| check_image(p).is_ok()) {
            Some(png) => picture(out, e, png, &rot),
            None => {
                let _ = write!(
                    out,
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"none\" stroke=\"#868e96\" stroke-width=\"{:.0}\" stroke-dasharray=\"700\"{rot}/>",
                    e.x,
                    e.y,
                    e.w,
                    e.h,
                    0.4 * PT_UM
                );
            }
        },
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
