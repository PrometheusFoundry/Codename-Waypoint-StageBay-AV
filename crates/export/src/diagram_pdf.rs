//! Patch diagrams as a vector PDF (AV OFFICE parity A15, slice L3): one landscape page per
//! diagram, scaled to fit, boxes and curves drawn as paths and text as real text. The caller
//! gives plain geometry (nodes, cubic curves), so this crate stays free of the library model.
//! Letter, built-in fonts, no clock: the same input gives the same bytes.

use crate::pdf::{PAGE_H, PAGE_W, assemble, escape, fit};

const M: i32 = 36;
const TOP: i32 = PAGE_H - M - 30;
const BOTTOM: i32 = M + 14;

/// A device box in diagram units (y grows downward).
pub struct DiagramNode {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub label: String,
}

/// A link: one cubic curve `p0 c1 c2 p3`, its label and the label anchor.
pub struct DiagramEdge {
    pub curve: [(i32, i32); 4],
    pub rgb: [u8; 3],
    pub label: String,
    pub label_at: (i32, i32),
}

/// A dashed frame around a group of devices, in diagram units.
pub struct DiagramFrame {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub label: String,
}

/// One page.
pub struct DiagramPage {
    pub heading: String,
    pub width: i32,
    pub height: i32,
    pub nodes: Vec<DiagramNode>,
    pub edges: Vec<DiagramEdge>,
    /// Drawn first, behind links and boxes.
    pub frames: Vec<DiagramFrame>,
}

pub struct DiagramMeta {
    pub title: String,
    pub date: String,
}

fn text(c: &mut String, bold: bool, size: f32, x: f32, y: f32, s: &str) {
    c.push_str(&format!(
        "BT /F{} {size:.2} Tf {x:.2} {y:.2} Td ({}) Tj ET\n",
        if bold { 2 } else { 1 },
        escape(s)
    ));
}

fn centered(c: &mut String, size: f32, cx: f32, y: f32, s: &str, limit: f32) {
    let s = fit(s, false, size.ceil() as i32, limit as i32);
    let w = crate::pdf::text_width(&s, false) as f32 * size / 1000.0;
    text(c, false, size, cx - w / 2.0, y, &s);
}

/// The set as a PDF. No pages still gives one page with the header.
pub fn diagrams_pdf(pages: &[DiagramPage], m: &DiagramMeta) -> Vec<u8> {
    let of = pages.len().max(1);
    let mut out: Vec<String> = Vec::new();
    for (i, p) in pages.iter().enumerate() {
        let mut c = String::new();
        text(
            &mut c,
            true,
            14.0,
            M as f32,
            (PAGE_H - M - 12) as f32,
            &fit(&p.heading, true, 14, 520),
        );
        let right = format!("{} - page {}/{of}", m.date, i + 1);
        text(
            &mut c,
            false,
            8.0,
            (PAGE_W - M - 200) as f32,
            (PAGE_H - M - 10) as f32,
            &fit(&right, false, 8, 200),
        );
        let aw = (PAGE_W - 2 * M) as f32;
        let ah = (TOP - BOTTOM) as f32;
        let s = (aw / p.width.max(1) as f32)
            .min(ah / p.height.max(1) as f32)
            .min(1.0);
        let ox = M as f32 + (aw - p.width as f32 * s) / 2.0;
        let px = |x: i32| ox + x as f32 * s;
        let py = |y: i32| TOP as f32 - y as f32 * s;
        let fs0 = (11.0 * s).max(5.0);
        for f in &p.frames {
            let (x, y, w, h) = (px(f.x), py(f.y + f.h), f.w as f32 * s, f.h as f32 * s);
            c.push_str(&format!(
                "0.55 0.55 0.55 RG 0.5 w [3 2] 0 d {x:.2} {y:.2} {w:.2} {h:.2} re S [] 0 d\n"
            ));
            let label = fit(
                &f.label,
                false,
                fs0.ceil() as i32,
                (w - 6.0).max(10.0) as i32,
            );
            text(&mut c, false, fs0 * 0.85, x + 3.0, y + h - fs0, &label);
        }
        for e in &p.edges {
            let [a, b, k, d] = e.curve;
            let [r, g, bl] = e.rgb.map(|v| v as f32 / 255.0);
            c.push_str(&format!(
                "{r:.3} {g:.3} {bl:.3} RG 1 w {:.2} {:.2} m {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c S\n",
                px(a.0), py(a.1), px(b.0), py(b.1), px(k.0), py(k.1), px(d.0), py(d.1)
            ));
        }
        c.push_str("0 0 0 RG 0.5 w\n");
        let fs = (11.0 * s).max(5.0);
        for e in &p.edges {
            centered(
                &mut c,
                fs * 0.85,
                px(e.label_at.0),
                py(e.label_at.1),
                &e.label,
                200.0,
            );
        }
        for n in &p.nodes {
            let (x, y, w, h) = (px(n.x), py(n.y + n.h), n.w as f32 * s, n.h as f32 * s);
            c.push_str(&format!(
                "0.95 0.95 0.95 rg {x:.2} {y:.2} {w:.2} {h:.2} re B 0 g\n"
            ));
            centered(
                &mut c,
                fs,
                x + w / 2.0,
                y + h / 2.0 - fs * 0.3,
                &n.label,
                w - 4.0,
            );
        }
        out.push(c);
    }
    if out.is_empty() {
        let mut c = String::new();
        text(
            &mut c,
            true,
            14.0,
            M as f32,
            (PAGE_H - M - 12) as f32,
            &fit(&m.title, true, 14, 520),
        );
        out.push(c);
    }
    assemble(&out, PAGE_W, PAGE_H, &m.title)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(label: &str) -> DiagramPage {
        DiagramPage {
            heading: "Show - VIDEO".into(),
            width: 400,
            height: 120,
            nodes: vec![
                DiagramNode {
                    x: 16,
                    y: 16,
                    w: 150,
                    h: 44,
                    label: label.into(),
                },
                DiagramNode {
                    x: 240,
                    y: 16,
                    w: 150,
                    h: 44,
                    label: "Proj".into(),
                },
            ],
            frames: vec![DiagramFrame {
                x: 4,
                y: 0,
                w: 392,
                h: 80,
                label: "FOH".into(),
            }],
            edges: vec![DiagramEdge {
                curve: [(166, 38), (200, 38), (200, 38), (240, 38)],
                rgb: [31, 111, 183],
                label: "SDI \u{b7} V1".into(),
                label_at: (203, 30),
            }],
        }
    }

    fn meta() -> DiagramMeta {
        DiagramMeta {
            title: "Show".into(),
            date: "2026-12-25".into(),
        }
    }

    #[test]
    fn it_is_a_deterministic_pdf_with_one_page_per_diagram() {
        let a = diagrams_pdf(&[page("Cam"), page("Cam 2")], &meta());
        assert!(a.starts_with(b"%PDF-1.4"));
        assert_eq!(a, diagrams_pdf(&[page("Cam"), page("Cam 2")], &meta()));
        assert!(String::from_utf8_lossy(&a).contains("/Count 2"));
    }

    #[test]
    fn text_is_escaped_and_curves_are_drawn() {
        let a = diagrams_pdf(&[page("Cam (A) \\ B")], &meta());
        let s = String::from_utf8_lossy(&a);
        assert!(s.contains("Cam \\(A\\) \\\\ B"), "{s}");
        assert!(s.contains(" c S"));
    }

    #[test]
    fn a_huge_diagram_is_scaled_into_the_page() {
        let mut p = page("Cam");
        p.width = 5000;
        p.height = 4000;
        p.nodes[1].x = 4800;
        let s = String::from_utf8_lossy(&diagrams_pdf(&[p], &meta())).into_owned();
        // x of the far box stays inside the 792 pt page
        for l in s.lines().filter(|l| l.ends_with(" re B 0 g")) {
            let x: f32 = l.split_whitespace().nth(4).unwrap().parse().unwrap();
            assert!((0.0..792.0).contains(&x), "{l}");
        }
    }

    #[test]
    fn no_pages_still_gives_a_page() {
        assert!(String::from_utf8_lossy(&diagrams_pdf(&[], &meta())).contains("/Count 1"));
    }
}
