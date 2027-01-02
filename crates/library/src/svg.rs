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

/// Characters that fit one line of a device box (150 px wide at 13 px, with a margin).
const LINE_CHARS: usize = 19;

/// A device name as at most two lines that fit the box: words are kept whole where they can
/// be, a longer word is cut, and what still does not fit ends with an ellipsis. The full
/// name stays available as the element's `<title>`.
pub(crate) fn wrap_label(label: &str) -> Vec<String> {
    let chars: Vec<char> = label
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .collect();
    if chars.len() <= LINE_CHARS {
        return vec![chars.into_iter().collect()];
    }
    // Break at the last space that keeps the first line inside the box.
    let cut = chars[..=LINE_CHARS]
        .iter()
        .rposition(|c| *c == ' ')
        .filter(|i| *i > 0)
        .unwrap_or(LINE_CHARS);
    let first: String = chars[..cut].iter().collect();
    let rest: Vec<char> = chars[cut..]
        .iter()
        .skip_while(|c| **c == ' ')
        .copied()
        .collect();
    let second = if rest.len() <= LINE_CHARS {
        rest.into_iter().collect()
    } else {
        let mut t: String = rest[..LINE_CHARS - 1].iter().collect();
        t.truncate(t.trim_end().len());
        t.push('\u{2026}');
        t
    };
    vec![first, second]
}

/// One diagram as a `<g>` block placed at vertical offset `y`; returns it and its height.
fn block(diagram: Diagram, title: &str, layout: &Layout, y: i32) -> (String, i32) {
    let mut s = format!(
        "<g transform=\"translate(0 {y})\">\n<text x=\"16\" y=\"19\" font-size=\"14\" font-weight=\"600\" fill=\"#111111\">{} \u{b7} {}</text>\n<g transform=\"translate(0 {HEAD})\">\n",
        esc(title),
        diagram.label()
    );
    for f in &layout.frames {
        s.push_str(&format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"4\" fill=\"none\" stroke=\"#888888\" stroke-dasharray=\"6 4\"/>\n<text x=\"{}\" y=\"{}\" font-size=\"11\" fill=\"#555555\">{}</text>\n",
            f.x,
            f.y,
            f.w,
            f.h,
            f.x + 6,
            f.y + 13,
            esc(&f.label)
        ));
    }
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
        let wrapped = wrap_label(&n.label);
        let cx = n.x + NODE_W / 2;
        // One line sits at the box middle; two lines are centred on it.
        let first_y = if wrapped.len() == 1 {
            n.y + NODE_H / 2 + 4
        } else {
            n.y + NODE_H / 2 - 4
        };
        let lines: String = wrapped
            .iter()
            .enumerate()
            .map(|(i, l)| {
                format!(
                    "<tspan x=\"{cx}\" y=\"{}\">{}</tspan>",
                    first_y + 15 * i as i32,
                    esc(l)
                )
            })
            .collect();
        s.push_str(&format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{NODE_W}\" height=\"{NODE_H}\" rx=\"2\" fill=\"#f2f2f2\" stroke=\"#333333\"/>\n<text text-anchor=\"middle\" font-size=\"13\" fill=\"#111111\"><title>{}</title>{}</text>\n",
            n.x,
            n.y,
            esc(&n.label),
            lines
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
