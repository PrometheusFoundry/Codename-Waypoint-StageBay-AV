//! Pixel map: one SVG with every wall as a grid of panels, each panel labelled with its first
//! pixel on the wall. Sizes are in pixels (1 SVG unit = 1 LED pixel). Disabled panels are left
//! out. Pure text output; wall names are XML-escaped.

use crate::LedProject;
use std::fmt::Write;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Walls are stacked top to bottom with a title line above each. Returns `None` when the project
/// has no wall, or when a wall names a panel type that does not exist (nothing is guessed).
pub fn pixel_map_svg(p: &LedProject) -> Option<String> {
    if p.walls.is_empty() {
        return None;
    }
    const GAP: u64 = 160;
    const TITLE: u64 = 120;
    let mut dims = Vec::new();
    for w in &p.walls {
        let s = p.panel_types.get(w.panel_type)?;
        dims.push((
            u64::from(w.cols) * u64::from(s.px_w),
            u64::from(w.rows) * u64::from(s.px_h),
        ));
    }
    let width = dims.iter().map(|d| d.0).max().unwrap_or(0).max(1);
    let height: u64 = dims.iter().map(|d| d.1 + TITLE + GAP).sum();
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {width} {height}\" width=\"{width}\" height=\"{height}\">\n<rect width=\"{width}\" height=\"{height}\" fill=\"#000\"/>\n"
    );
    let mut top = 0u64;
    for (w, (ww, wh)) in p.walls.iter().zip(&dims) {
        let s = &p.panel_types[w.panel_type];
        let _ = writeln!(
            out,
            "<text x=\"0\" y=\"{}\" fill=\"#fff\" font-family=\"monospace\" font-size=\"72\">{} \u{b7} {} x {} px</text>",
            top + 80,
            esc(&w.name),
            ww,
            wh
        );
        let y0 = top + TITLE;
        for r in 0..w.rows {
            for c in 0..w.cols {
                if w.disabled.contains(&crate::Cell::new(c, r)) {
                    continue;
                }
                let x = u64::from(c) * u64::from(s.px_w);
                let y = y0 + u64::from(r) * u64::from(s.px_h);
                let tone = if (c + r) % 2 == 0 {
                    "#2a2a2a"
                } else {
                    "#3a3a3a"
                };
                let _ = writeln!(
                    out,
                    "<rect x=\"{x}\" y=\"{y}\" width=\"{}\" height=\"{}\" fill=\"{tone}\" stroke=\"#0f0\" stroke-width=\"2\"/>",
                    s.px_w, s.px_h
                );
                let _ = writeln!(
                    out,
                    "<text x=\"{}\" y=\"{}\" fill=\"#fff\" font-family=\"monospace\" font-size=\"{}\" text-anchor=\"middle\" dominant-baseline=\"central\">{},{}</text>",
                    x + u64::from(s.px_w) / 2,
                    y + u64::from(s.px_h) / 2,
                    (s.px_w / 6).max(8),
                    x,
                    y - y0
                );
            }
        }
        top += TITLE + wh + GAP;
    }
    out.push_str("</svg>\n");
    Some(out)
}

/// One processor's input canvas as an SVG: the canvas outline and each wall's window, in input
/// pixels (1 unit = 1 pixel). `None` for an unknown processor.
pub fn canvas_svg(
    p: &LedProject,
    rep: &crate::analysis::Report,
    processor_id: u32,
) -> Option<String> {
    let pr = p.processors.iter().find(|x| x.id == processor_id)?;
    let r = rep.processors.get(&processor_id)?;
    let (w, h) = (pr.input_w.max(1), pr.input_h.max(1));
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" width=\"360\" class=\"led-canvas\" role=\"img\">\n<rect width=\"{w}\" height=\"{h}\" fill=\"#111\" stroke=\"#888\" stroke-width=\"6\"/>\n"
    );
    let size = i64::from((h / 24).max(24));
    for sl in &r.slots {
        let hue = (sl.wall as u32 * 47) % 360;
        let _ = writeln!(
            out,
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"hsl({hue} 55% 42%)\" stroke=\"#fff\" stroke-width=\"4\"/>",
            sl.x, sl.y, sl.w, sl.h
        );
        let label = format!(
            "{} {}\u{d7}{} @ {},{}",
            esc(&p.walls[sl.wall].name),
            sl.w,
            sl.h,
            sl.x,
            sl.y
        );
        let _ = writeln!(
            out,
            "<text x=\"{}\" y=\"{}\" fill=\"#fff\" font-family=\"sans-serif\" font-size=\"{}\">{label}</text>",
            sl.x + 12,
            sl.y + size + 8,
            size
        );
    }
    out.push_str("</svg>\n");
    Some(out)
}
