//! Standalone SVG of a laid-out sub-diagram (slice L3), for print and hand-off. Print palette
//! (white page, dark lines) and fixed sizes: it is a file, not the themed page. Every text
//! comes from user data and is escaped.

use crate::Diagram;
use crate::layout::{Layout, NODE_H, NODE_W};

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&apos;"),
            c if c.is_control() => o.push(' '),
            c => o.push(c),
        }
    }
    o
}

fn colour(d: Diagram) -> &'static str {
    match d {
        Diagram::Master => "#333333",
        Diagram::Video => "#1f6fb7",
        Diagram::Network => "#1c7f56",
        Diagram::Sync => "#a87510",
        Diagram::Audio => "#6a55b5",
        Diagram::Usb => "#555555",
        Diagram::Power => "#b83a3a",
    }
}

/// Print colour of a diagram as RGB bytes (same palette as the SVG).
pub fn rgb(d: Diagram) -> [u8; 3] {
    let h = colour(d).trim_start_matches('#');
    let v = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0);
    [v(0), v(2), v(4)]
}

const HEAD: i32 = 28;

/// One diagram as a `<g>` block placed at vertical offset `y`; returns it and its height.
fn block(diagram: Diagram, title: &str, layout: &Layout, y: i32) -> (String, i32) {
    let mut s = format!(
        "<g transform=\"translate(0 {y})\">\n<text x=\"16\" y=\"19\" font-size=\"14\" font-weight=\"600\" fill=\"#111111\">{} \u{b7} {}</text>\n<g transform=\"translate(0 {HEAD})\">\n",
        esc(title),
        diagram.label()
    );
    for e in &layout.edges {
        s.push_str(&format!(
            "<path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.5\"/>\n<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"11\" fill=\"#444444\">{}</text>\n",
            e.path,
            colour(e.family.diagram()),
            e.label_at.0,
            e.label_at.1,
            esc(&format!("{} \u{b7} {}", e.family.label(), e.wires.join(", ")))
        ));
    }
    for n in &layout.nodes {
        s.push_str(&format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{NODE_W}\" height=\"{NODE_H}\" rx=\"2\" fill=\"#f2f2f2\" stroke=\"#333333\"/>\n<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"13\" fill=\"#111111\">{}</text>\n",
            n.x,
            n.y,
            n.x + NODE_W / 2,
            n.y + NODE_H / 2 + 4,
            esc(&n.label)
        ));
    }
    s.push_str("</g>\n</g>\n");
    (s, layout.height + HEAD)
}

/// SVG document of one diagram, titled `title` (the diagram name is added).
pub fn to_svg(diagram: Diagram, title: &str, layout: &Layout) -> String {
    sheet(title, &[(diagram, layout.clone())])
}

/// One SVG with several diagrams stacked, each under its own heading.
pub fn sheet(title: &str, diagrams: &[(Diagram, Layout)]) -> String {
    let gap = 24;
    let w = diagrams
        .iter()
        .map(|(_, l)| l.width)
        .max()
        .unwrap_or(0)
        .max(1);
    let mut y = 0;
    let mut body = String::new();
    for (d, l) in diagrams {
        let (g, h) = block(*d, title, l, y);
        body.push_str(&g);
        y += h + gap;
    }
    let h = (y - gap).max(1);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" font-family=\"sans-serif\">\n<rect width=\"{w}\" height=\"{h}\" fill=\"#ffffff\"/>\n{body}</svg>\n"
    )
}
