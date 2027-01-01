//! SVG of the open plan with its traced cable routes (ADR-0022). Vector, offline and
//! deterministic. Drawing coordinates are display only: every length written here is the
//! takeoff's, through the same display format as the other exports. An unresolved cable is
//! drawn dashed and labelled "?" (never a length). Text is escaped.

use crate::texts::t;
use crate::{ExportError, ExportMeta, check_generated_at, five_lengths, len_text};
use cablepath_app_dto::PlanStateDto;
use std::fmt::Write;

const WIDTH: f64 = 1600.0;
const MARGIN: f64 = 40.0;
const LEGEND_ROW: f64 = 22.0;
const PALETTE: [&str; 8] = [
    "#d9480f", "#1971c2", "#2f9e44", "#9c36b5", "#e8590c", "#0c8599", "#c2255c", "#5c7cfa",
];

fn esc(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '&' => "&amp;".to_string(),
            '<' => "&lt;".to_string(),
            '>' => "&gt;".to_string(),
            '"' => "&quot;".to_string(),
            c if c.is_control() => " ".to_string(),
            c => c.to_string(),
        })
        .collect()
}

fn num(v: f64) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

pub fn plan_svg(state: &PlanStateDto, meta: &ExportMeta) -> Result<String, ExportError> {
    check_generated_at(&meta.generated_at)?;
    let [min_x, min_y, max_x, max_y] = state.plan.extents;
    let (dw, dh) = ((max_x - min_x).max(1e-9), (max_y - min_y).max(1e-9));
    let scale = (WIDTH - 2.0 * MARGIN) / dw;
    let draw_h = dh * scale;
    let routes = &state.snapshot.routes;
    let legend_h = LEGEND_ROW * (routes.len() as f64 + 1.0);
    let total_h = MARGIN * 2.0 + 30.0 + draw_h + legend_h;
    let px = |x: f64| MARGIN + (x - min_x) * scale;
    let py = |y: f64| MARGIN + 30.0 + (max_y - y) * scale;
    let mut s = String::new();
    let status = if meta.approved {
        "APPROUVÉ"
    } else {
        "BROUILLON"
    };
    let status = if meta.lang == cablepath_app_dto::i18n_msg::ExportLang::En {
        if meta.approved { "APPROVED" } else { "DRAFT" }
    } else {
        status
    };
    let _ = writeln!(
        s,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\" font-family=\"sans-serif\">",
        num(WIDTH),
        num(total_h),
        num(WIDTH),
        num(total_h)
    );
    let _ = writeln!(s, "<rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/>");
    let synth = if meta.synthetic { " · SYNTHETIC" } else { "" };
    let _ = writeln!(
        s,
        "<text x=\"{}\" y=\"26\" font-size=\"16\" font-weight=\"bold\">{} — {}{} · {} · {}</text>",
        num(MARGIN),
        esc(&meta.project_name),
        esc(&state.plan.file_name),
        synth,
        status,
        esc(&meta.generated_at)
    );
    for p in &state.plan.paths {
        if p.points.len() < 2 {
            continue;
        }
        let pts: Vec<String> = p
            .points
            .iter()
            .map(|q| format!("{},{}", num(px(q[0])), num(py(q[1]))))
            .collect();
        let tag = if p.closed { "polygon" } else { "polyline" };
        let _ = writeln!(
            s,
            "<{tag} points=\"{}\" fill=\"none\" stroke=\"#868e96\" stroke-width=\"0.6\"/>",
            pts.join(" ")
        );
    }
    for b in &state.plan.equipment {
        let (x, y) = (px(b.at[0]), py(b.at[1]));
        let _ = writeln!(
            s,
            "<rect x=\"{}\" y=\"{}\" width=\"6\" height=\"6\" fill=\"#343a40\"/>",
            num(x - 3.0),
            num(y - 3.0)
        );
        if let Some(tag) = &b.tag {
            let _ = writeln!(
                s,
                "<text x=\"{}\" y=\"{}\" font-size=\"9\" fill=\"#343a40\">{}</text>",
                num(x + 5.0),
                num(y - 4.0),
                esc(tag)
            );
        }
    }
    for (i, (route, res)) in routes.iter().zip(&state.snapshot.results).enumerate() {
        let color = PALETTE[i % PALETTE.len()];
        let f = five_lengths(res);
        let len = f.required_um.map(|um| len_text(um, &meta.length_format));
        let Some(path) = state.traced.iter().find(|p| p.route_id == route.route_id) else {
            continue;
        };
        if path.points.len() < 2 {
            continue;
        }
        let pts: Vec<String> = path
            .points
            .iter()
            .map(|q| format!("{},{}", num(px(q[0])), num(py(q[1]))))
            .collect();
        let dash = if len.is_some() {
            ""
        } else {
            " stroke-dasharray=\"6 4\""
        };
        let _ = writeln!(
            s,
            "<polyline points=\"{}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"2.2\"{dash}/>",
            pts.join(" ")
        );
        let mid = path.points[path.points.len() / 2];
        let _ = writeln!(
            s,
            "<text x=\"{}\" y=\"{}\" font-size=\"10\" font-weight=\"bold\" fill=\"{color}\">{} {}</text>",
            num(px(mid[0]) + 4.0),
            num(py(mid[1]) - 4.0),
            esc(&route.route_id),
            esc(len.as_deref().unwrap_or("?"))
        );
    }
    // Legend: one row per cable, same lengths as the takeoff.
    let mut y = MARGIN + 30.0 + draw_h + 24.0;
    let _ = writeln!(
        s,
        "<text x=\"{}\" y=\"{}\" font-size=\"12\" font-weight=\"bold\">{} ({})</text>",
        num(MARGIN),
        num(y),
        esc(t(meta.lang, "Câble")),
        esc(meta.length_format.unit_label())
    );
    for (i, (route, res)) in routes.iter().zip(&state.snapshot.results).enumerate() {
        y += LEGEND_ROW;
        let color = PALETTE[i % PALETTE.len()];
        let f = five_lengths(res);
        let len = f
            .required_um
            .map_or_else(|| "?".to_string(), |um| len_text(um, &meta.length_format));
        let ends = format!(
            "{} → {}",
            route.from.as_deref().unwrap_or(""),
            route.to.as_deref().unwrap_or("")
        );
        let parts: Vec<&str> = [
            route.route_id.as_str(),
            ends.as_str(),
            route.department.as_deref().unwrap_or(""),
            route.route_type.as_deref().unwrap_or(""),
            len.as_str(),
        ]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect();
        let _ = writeln!(
            s,
            "<rect x=\"{}\" y=\"{}\" width=\"14\" height=\"4\" fill=\"{color}\"/><text x=\"{}\" y=\"{}\" font-size=\"11\">{}</text>",
            num(MARGIN),
            num(y - 5.0),
            num(MARGIN + 22.0),
            num(y),
            esc(&parts.join(" · "))
        );
    }
    s.push_str("</svg>\n");
    Ok(s)
}

/// Draw an SVG (from [`plan_svg`]) to a PNG, offline, with a white background.
/// Text uses the fonts installed on the machine; with none, the lines and
/// colours are still drawn and the text is left out. Pixels can differ a
/// little between machines (fonts), so this output is not byte-golden.
/// `max_px` limits the longer side of the picture.
pub fn plan_png(svg: &str, max_px: u32) -> Result<Vec<u8>, ExportError> {
    use resvg::{tiny_skia, usvg};
    let err = |m: String| ExportError::Render(m);
    let fonts = usvg::FontdbResolver::system();
    let resolvers = usvg::Resolvers {
        font: &fonts,
        ..Default::default()
    };
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default(), &resolvers)
        .map_err(|e| err(e.to_string()))?;
    let size = tree.size();
    let longest = size.width().max(size.height()).max(1.0);
    let k = (max_px.clamp(64, 8192) as f32 / longest).min(2.0);
    let (w, h) = (
        (size.width() * k).ceil() as u32,
        (size.height() * k).ceil() as u32,
    );
    let mut pixmap = tiny_skia::Pixmap::new(w.max(1), h.max(1))
        .ok_or_else(|| err("image trop grande".into()))?;
    pixmap.fill(tiny_skia::Color::WHITE);
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(k, k),
        &mut pixmap.as_mut(),
    );
    pixmap.encode_png().map_err(|e| err(e.to_string()))
}
