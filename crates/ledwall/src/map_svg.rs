//! The 2D map of one wall: panels with run paths, arrows and labels, as one SVG string.
//!
//! Layers follow ledwalltool's 2D Map (MIT, samandrsn/ledwalltool): Data and Power draw each run
//! as a coloured path with its panel numbers, an arrow on the last panel and a label pill on the
//! first; Processors colours panels by the processor driving them and outlines split zones;
//! Structure labels panels `column.row` and tags rigging attach points. Pure text output; every
//! name is XML-escaped. Panels carry `data-c` and `data-r` so a page can handle clicks by
//! delegation. Row 0 is the bottom row.

use crate::analysis::Report;
use crate::{Cell, LedProject, RigItem};
use std::collections::BTreeMap;
use std::fmt::Write;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Data,
    Power,
    Processors,
    Structure,
}

impl Layer {
    pub const ALL: [Layer; 4] = [
        Layer::Data,
        Layer::Power,
        Layer::Processors,
        Layer::Structure,
    ];
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Colour of run `i`: golden-angle hues so neighbours differ, brighter for power.
pub fn run_hue(i: usize, power: bool) -> String {
    let h = (i * 137 + if power { 30 } else { 200 }) % 360;
    format!("hsl({h} 70% {}%)", if power { 62 } else { 58 })
}

/// Colour of a processor id.
pub fn processor_hue(id: Option<u32>) -> String {
    match id {
        Some(i) => format!("hsl({} 55% 55%)", (i as usize * 97 + 20) % 360),
        None => "hsl(0 0% 40%)".to_string(),
    }
}

struct Stroke {
    cells: Vec<Cell>,
    run: usize,
    label: String,
    sub: String,
    end: Option<String>,
}

/// SVG of wall `at`. `selected` highlights one run of Data or Power. `None` when the wall or its
/// report does not exist.
pub fn map_svg(
    p: &LedProject,
    rep: &Report,
    at: usize,
    layer: Layer,
    selected: Option<usize>,
) -> Option<String> {
    let w = p.walls.get(at)?;
    let wr = rep.walls.get(&at)?;
    if w.cols == 0 || w.rows == 0 {
        return None;
    }
    // Panel cell size keeps the panel's real aspect; the longest side of the wall is ~960 units.
    let (pw, ph) = (
        wr.spec.width.um().max(1) as f64,
        wr.spec.height.um().max(1) as f64,
    );
    let scale = 960.0
        / (f64::from(w.cols) * pw)
            .max(f64::from(w.rows) * ph)
            .max(1.0);
    let (cw, ch) = ((pw * scale).max(14.0), (ph * scale).max(14.0));
    let fs = (cw.min(ch) * 0.2).clamp(8.0, 16.0);
    // Data layer: a strip above the wall with the distro or converter each port cable leaves from, a circle
    // per port over its first column and the cable length (ledwalltool's distro strip).
    let strip_lines: Vec<crate::schedule::CableLine> = if layer == Layer::Data {
        crate::schedule::cables(p, rep, &[at])
            .into_iter()
            .filter(|l| {
                l.kind == crate::WiringKind::Data
                    && l.medium == crate::lengths::CableMedium::Cat
                    && l.wall_index == Some(at)
                    && l.start.is_some()
            })
            .collect()
    } else {
        Vec::new()
    };
    let strip_h = if strip_lines.is_empty() { 0.0 } else { 46.0 };
    let (ml, mt, mr, mb) = (60.0, 34.0 + strip_h, 52.0, 40.0);
    let (gw, gh) = (cw * f64::from(w.cols), ch * f64::from(w.rows));
    let (vw, vh) = (gw + ml + mr, gh + mt + mb);
    let rect = |c: Cell| -> (f64, f64) {
        (
            ml + f64::from(c.c) * cw,
            mt + f64::from(w.rows - 1 - c.r) * ch,
        )
    };
    let centre = |c: Cell| -> (f64, f64) {
        let (x, y) = rect(c);
        (x + cw / 2.0, y + ch / 2.0)
    };

    let power = layer == Layer::Power;
    let strokes: Vec<Stroke> = match layer {
        Layer::Data => wr
            .data_runs
            .iter()
            .enumerate()
            .map(|(i, r)| Stroke {
                cells: r.cells.clone(),
                run: i,
                label: r.label.clone(),
                sub: String::new(),
                end: r.backfeed_label.as_ref().map(|b| format!("BF {b}")),
            })
            .collect(),
        Layer::Power => wr
            .power_runs
            .iter()
            .enumerate()
            .flat_map(|(i, r)| {
                r.legs.iter().enumerate().map(move |(li, leg)| Stroke {
                    cells: leg.clone(),
                    run: i,
                    label: r.leg_label(li),
                    sub: [r.phase.clone(), if li == 0 { r.soca.clone() } else { None }]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>()
                        .join(" \u{b7} "),
                    end: None,
                })
            })
            .collect(),
        _ => Vec::new(),
    };
    let mut pos: BTreeMap<Cell, (usize, usize)> = BTreeMap::new();
    for s in &strokes {
        for (i, c) in s.cells.iter().enumerate() {
            pos.insert(*c, (s.run, i));
        }
    }
    let feeds = w.feeds();
    let mut feed_of: BTreeMap<Cell, usize> = BTreeMap::new();
    for f in &feeds {
        for c in &f.cells {
            feed_of.insert(*c, f.index);
        }
    }

    let mut o = String::new();
    let _ = write!(
        o,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {vw:.0} {vh:.0}\" font-family=\"Source Sans 3, sans-serif\" data-layer=\"{}\">",
        match layer {
            Layer::Data => "data",
            Layer::Power => "power",
            Layer::Processors => "processors",
            Layer::Structure => "structure",
        }
    );
    for r in 0..w.rows {
        for c in 0..w.cols {
            let cell = Cell::new(c, r);
            let (x, y) = rect(cell);
            if !w.is_enabled(cell) {
                let _ = write!(
                    o,
                    "<g data-c=\"{c}\" data-r=\"{r}\" class=\"off\"><rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{cw:.1}\" height=\"{ch:.1}\" fill=\"none\" stroke=\"#777\" stroke-width=\"0.8\" stroke-dasharray=\"4 4\"/><path d=\"M{:.1} {:.1}L{:.1} {:.1}M{:.1} {:.1}L{:.1} {:.1}\" stroke=\"#777\" stroke-width=\"0.8\"/></g>",
                    x + cw * 0.3,
                    y + ch * 0.3,
                    x + cw * 0.7,
                    y + ch * 0.7,
                    x + cw * 0.7,
                    y + ch * 0.3,
                    x + cw * 0.3,
                    y + ch * 0.7
                );
                continue;
            }
            let odd = (c + r) % 2 == 0;
            let at_cell = pos.get(&cell).copied();
            let (fill, op) = match layer {
                Layer::Processors => {
                    let f = feed_of.get(&cell).copied().unwrap_or(0);
                    (
                        processor_hue(feeds.get(f).and_then(|f| f.processor)),
                        if odd { 0.55 } else { 0.42 },
                    )
                }
                Layer::Structure => (
                    format!("#{}", esc(&w.color_hex)),
                    if odd { 0.42 } else { 0.32 },
                ),
                _ => match at_cell {
                    Some((run, _)) => (
                        run_hue(run, power),
                        if Some(run) == selected { 0.6 } else { 0.34 },
                    ),
                    None => ("#888".to_string(), 0.15),
                },
            };
            let hot = layer != Layer::Processors
                && layer != Layer::Structure
                && at_cell.map(|a| a.0) == selected
                && selected.is_some();
            let _ = write!(
                o,
                "<g data-c=\"{c}\" data-r=\"{r}\"><rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{cw:.1}\" height=\"{ch:.1}\" fill=\"{fill}\" fill-opacity=\"{op}\" stroke=\"#000\" stroke-opacity=\"0.85\" stroke-width=\"{}\"/>",
                if hot { 1.6 } else { 0.7 }
            );
            if let Some((_, idx)) = at_cell {
                let _ = write!(
                    o,
                    "<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"{fs:.1}\" text-anchor=\"end\" fill=\"#ebebeb\" fill-opacity=\"0.78\">{}</text>",
                    x + cw - fs * 0.35,
                    y + fs * 1.05,
                    idx + 1
                );
            } else if matches!(layer, Layer::Data | Layer::Power) {
                let (mx, my) = centre(cell);
                let _ = write!(
                    o,
                    "<text x=\"{mx:.1}\" y=\"{:.1}\" font-size=\"{:.1}\" font-weight=\"700\" text-anchor=\"middle\" fill=\"#e5484d\">!</text>",
                    my + fs * 0.5,
                    fs * 1.5
                );
            }
            if layer == Layer::Structure {
                let _ = write!(
                    o,
                    "<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"{:.1}\" fill=\"#ebebeb\" fill-opacity=\"0.55\">{}.{}</text>",
                    x + fs * 0.35,
                    y + ch - fs * 0.35,
                    fs * 0.85,
                    c + 1,
                    r + 1
                );
            }
            o.push_str("</g>");
        }
    }

    // Run paths, arrow, start pill, backfeed tag.
    for s in strokes.iter().filter(|s| !s.cells.is_empty()) {
        let col = run_hue(s.run, power);
        let pts: Vec<(f64, f64)> = s.cells.iter().map(|c| centre(*c)).collect();
        let d: String = pts
            .iter()
            .enumerate()
            .map(|(i, (x, y))| format!("{}{x:.1} {y:.1}", if i == 0 { "M" } else { "L" }))
            .collect();
        let _ = write!(
            o,
            "<g class=\"run\" data-run=\"{}\" pointer-events=\"none\"><path d=\"{d}\" fill=\"none\" stroke=\"#000\" stroke-opacity=\"0.85\" stroke-width=\"{:.1}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/><path d=\"{d}\" fill=\"none\" stroke=\"{col}\" stroke-width=\"{:.1}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
            s.run,
            fs * 0.32,
            fs * 0.17
        );
        if pts.len() > 1 {
            let (a, b) = (pts[pts.len() - 2], pts[pts.len() - 1]);
            let ang = (b.1 - a.1).atan2(b.0 - a.0);
            let sz = fs * 0.8;
            let tip = (b.0 + ang.cos() * sz * 0.6, b.1 + ang.sin() * sz * 0.6);
            let l = (
                b.0 - ang.cos() * sz * 0.4 + ang.sin() * sz * 0.55,
                b.1 - ang.sin() * sz * 0.4 - ang.cos() * sz * 0.55,
            );
            let r = (
                b.0 - ang.cos() * sz * 0.4 - ang.sin() * sz * 0.55,
                b.1 - ang.sin() * sz * 0.4 + ang.cos() * sz * 0.55,
            );
            let _ = write!(
                o,
                "<path d=\"M{:.1} {:.1}L{:.1} {:.1}L{:.1} {:.1}Z\" fill=\"{col}\" stroke=\"#000\" stroke-width=\"0.7\"/>",
                tip.0, tip.1, l.0, l.1, r.0, r.1
            );
        }
        let tw = s.label.chars().count() as f64 * fs * 0.62 + fs * 0.9;
        let (px, py) = pts[0];
        let _ = write!(
            o,
            "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{tw:.1}\" height=\"{:.1}\" rx=\"{:.1}\" fill=\"{col}\" stroke=\"#000\" stroke-opacity=\"0.8\" stroke-width=\"0.7\"/><text x=\"{px:.1}\" y=\"{:.1}\" font-size=\"{fs:.1}\" font-weight=\"700\" text-anchor=\"middle\" fill=\"#000\">{}</text>",
            px - tw / 2.0,
            py - fs * 0.85,
            fs * 1.7,
            fs * 0.3,
            py + fs * 0.35,
            esc(&s.label)
        );
        if !s.sub.is_empty() {
            let _ = write!(
                o,
                "<text x=\"{px:.1}\" y=\"{:.1}\" font-size=\"{:.1}\" text-anchor=\"middle\" fill=\"#ebebeb\">{}</text>",
                py + fs * 1.9,
                fs * 0.8,
                esc(&s.sub)
            );
        }
        if let (Some(end), Some(&(lx, ly))) = (&s.end, pts.last()) {
            let ew = end.chars().count() as f64 * fs * 0.55 + fs * 0.8;
            let _ = write!(
                o,
                "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{ew:.1}\" height=\"{:.1}\" rx=\"{:.1}\" fill=\"#000\" fill-opacity=\"0.8\" stroke=\"{col}\" stroke-dasharray=\"3 2\"/><text x=\"{lx:.1}\" y=\"{:.1}\" font-size=\"{:.1}\" font-weight=\"700\" text-anchor=\"middle\" fill=\"{col}\">{}</text>",
                lx - ew / 2.0,
                ly + fs * 0.7,
                fs * 1.4,
                fs * 0.3,
                ly + fs * 1.7,
                fs * 0.85,
                esc(end)
            );
        }
        o.push_str("</g>");
    }

    // Processor zones: dashed outline between panels on different processors, a pill per zone.
    if feeds.len() > 1 {
        let mut edges = String::new();
        for r in 0..w.rows {
            for c in 0..w.cols {
                let cell = Cell::new(c, r);
                let f = feed_of.get(&cell).copied().unwrap_or(0);
                let (x, y) = rect(cell);
                if c + 1 < w.cols && feed_of.get(&Cell::new(c + 1, r)).copied().unwrap_or(0) != f {
                    let _ = write!(edges, "M{:.1} {y:.1}L{:.1} {:.1}", x + cw, x + cw, y + ch);
                }
                if r + 1 < w.rows && feed_of.get(&Cell::new(c, r + 1)).copied().unwrap_or(0) != f {
                    let _ = write!(edges, "M{x:.1} {y:.1}L{:.1} {y:.1}", x + cw);
                }
            }
        }
        let _ = write!(
            o,
            "<g pointer-events=\"none\"><path d=\"{edges}\" fill=\"none\" stroke=\"#000\" stroke-width=\"5\"/><path d=\"{edges}\" fill=\"none\" stroke=\"#fff\" stroke-width=\"2.5\" stroke-dasharray=\"8 5\"/>"
        );
        for f in feeds.iter().filter(|f| !f.is_empty()) {
            let top = f.cells.iter().map(|c| c.r).max().unwrap_or(0);
            let left = f
                .cells
                .iter()
                .filter(|c| c.r == top)
                .map(|c| c.c)
                .min()
                .unwrap_or(0);
            let (x, y) = rect(Cell::new(left, top));
            let name = f
                .processor
                .and_then(|id| p.processors.iter().find(|x| x.id == id))
                .map_or("\u{2014}".to_string(), |x| x.name.clone());
            let text = format!("{} \u{b7} {}", f.tag, name);
            let tw = text.chars().count() as f64 * 6.4 + 14.0;
            let _ = write!(
                o,
                "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{tw:.1}\" height=\"17\" rx=\"8.5\" fill=\"{}\" stroke=\"#000\" stroke-opacity=\"0.8\" stroke-width=\"0.8\"/><text x=\"{:.1}\" y=\"{:.1}\" font-size=\"11\" font-weight=\"600\" fill=\"#fff\">{}</text>",
                x + 4.0,
                y + 4.0,
                processor_hue(f.processor),
                x + 11.0,
                y + 16.0,
                esc(&text)
            );
        }
        o.push_str("</g>");
    }

    // Rigging attach tags, lettered in the order of the rig list.
    if layer == Layer::Structure {
        let items: Vec<&RigItem> = w.rig.iter().filter(|i| i.quantity(w) > 0).collect();
        let row = if w.flown { w.rows - 1 } else { 0 };
        for (i, it) in items.iter().enumerate() {
            let letter = char::from(b'A' + (i % 26) as u8);
            for c in it.attach_columns(w) {
                let (x, y) = rect(Cell::new(c, row));
                let (bw, bh) = ((fs * 1.4).max(12.0), (fs * 1.25).max(11.0));
                let cx = x + cw / 2.0 + (i as f64 - (items.len() as f64 - 1.0) / 2.0) * (bw + 2.0);
                let cy = if w.flown {
                    y + bh * 0.7
                } else {
                    y + ch - bh * 0.7
                };
                let _ = write!(
                    o,
                    "<g pointer-events=\"none\"><rect x=\"{:.1}\" y=\"{:.1}\" width=\"{bw:.1}\" height=\"{bh:.1}\" rx=\"2.5\" fill=\"#1f4590\" stroke=\"#fff\" stroke-opacity=\"0.8\" stroke-width=\"0.8\"/><text x=\"{cx:.1}\" y=\"{:.1}\" font-size=\"{:.1}\" font-weight=\"700\" text-anchor=\"middle\" fill=\"#fff\">{letter}</text></g>",
                    cx - bw / 2.0,
                    cy - bh / 2.0,
                    cy + bh * 0.25,
                    bh * 0.7
                );
            }
        }
    }

    // Hinge tags (below the columns, left of the rows) and the rulers.
    let tag = |o: &mut String, x: f64, y: f64, mdeg: i32| {
        let on = mdeg != 0;
        let _ = write!(
            o,
            "<g pointer-events=\"none\"><rect x=\"{:.1}\" y=\"{y:.1}\" width=\"40\" height=\"16\" rx=\"4\" fill=\"{}\" fill-opacity=\"{}\"/><text x=\"{x:.1}\" y=\"{:.1}\" font-size=\"10\" font-weight=\"600\" text-anchor=\"middle\" fill=\"#fff\">{:+.1}\u{b0}</text></g>",
            x - 20.0,
            if on { "#2a9d5c" } else { "#555" },
            if on { 1.0 } else { 0.5 },
            y + 12.0,
            f64::from(mdeg) / 1000.0
        );
    };
    for i in 0..w.cols.saturating_sub(1) as usize {
        let a = w.col_angle(i);
        if a != 0 || layer == Layer::Structure {
            tag(&mut o, ml + (i as f64 + 1.0) * cw, mt + gh + 8.0, a);
        }
    }
    for i in 0..w.rows.saturating_sub(1) as usize {
        let a = w.row_angle(i);
        if a != 0 || layer == Layer::Structure {
            // After row i counted from the bottom: the boundary above it.
            let y = mt + f64::from(w.rows - 1 - i as u32) * ch;
            tag(&mut o, ml - 26.0, y - 8.0, a);
        }
    }
    for c in 0..w.cols {
        let _ = write!(
            o,
            "<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"10\" text-anchor=\"middle\" fill=\"#9aa0a6\">{}</text>",
            ml + (f64::from(c) + 0.5) * cw,
            mt - 10.0,
            c + 1
        );
    }
    for r in 0..w.rows {
        let _ = write!(
            o,
            "<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"10\" fill=\"#9aa0a6\">R{}</text>",
            ml + gw + 8.0,
            mt + f64::from(w.rows - 1 - r) * ch + ch / 2.0 + 3.5,
            r + 1
        );
    }
    if strip_h > 0.0 {
        let units = p.settings.units;
        let colx = |c: Cell| ml + (f64::from(c.c) + 0.5) * cw;
        // One chip per source, spanning its ports.
        let mut chips: BTreeMap<&str, (f64, f64, &str)> = BTreeMap::new();
        for l in &strip_lines {
            let Some(st) = l.start else { continue };
            let x = colx(st);
            let e = chips.entry(l.source.as_str()).or_insert((
                x,
                x,
                l.source_color_hex.unwrap_or("888888"),
            ));
            e.0 = e.0.min(x);
            e.1 = e.1.max(x);
        }
        let _ = write!(
            o,
            "<g class=\"distro-strip\" data-testid=\"led-distro-strip\">"
        );
        for (name, (x0, x1, hex)) in &chips {
            let _ = write!(
                o,
                "<rect x=\"{:.1}\" y=\"2\" width=\"{:.1}\" height=\"14\" rx=\"4\" fill=\"#{}\" fill-opacity=\"0.85\"/><text x=\"{:.1}\" y=\"12.5\" font-size=\"10\" font-weight=\"600\" text-anchor=\"middle\" fill=\"#fff\">{}</text>",
                x0 - 14.0,
                (x1 - x0) + 28.0,
                esc(hex),
                (x0 + x1) / 2.0,
                esc(name)
            );
        }
        for l in &strip_lines {
            let Some(st) = l.start else { continue };
            let x = colx(st);
            let (cy, r) = (28.0, 8.0);
            let _ = write!(
                o,
                "<path d=\"M{x:.1} {:.1}L{x:.1} {:.1}\" stroke=\"#9aa\" stroke-width=\"1\"/><circle cx=\"{x:.1}\" cy=\"{cy}\" r=\"{r}\" fill=\"#{}\" stroke=\"#fff\" stroke-width=\"0.8\"/>",
                cy + r,
                mt - 2.0,
                esc(l.source_color_hex.unwrap_or("888888")),
            );
            let port = l.from.rsplit(['-', ' ']).next().unwrap_or("");
            let _ = write!(
                o,
                "<text x=\"{x:.1}\" y=\"{:.1}\" font-size=\"8\" font-weight=\"700\" text-anchor=\"middle\" fill=\"#fff\">{}</text>",
                cy + 2.8,
                esc(port)
            );
            if let Some(len) = l.length {
                let _ = write!(
                    o,
                    "<text x=\"{x:.1}\" y=\"{:.1}\" font-size=\"8\" text-anchor=\"middle\" fill=\"#cfd6dd\">{}</text>",
                    cy + r + 9.0,
                    esc(&crate::labels::length_text(len.um(), units))
                );
            }
        }
        o.push_str("</g>");
    }
    o.push_str("</svg>");
    Some(o)
}

#[cfg(all(test, feature = "import"))]
mod tests {
    use super::*;
    use crate::analysis::analyze;
    use crate::examples::SAMPLES;
    use crate::import::import_ledwall;

    fn demo() -> LedProject {
        import_ledwall(SAMPLES[0].1).expect("sample").project
    }

    #[test]
    fn every_layer_draws_every_wall() {
        let p = demo();
        let rep = analyze(&p);
        for at in 0..p.walls.len() {
            for l in Layer::ALL {
                let s = map_svg(&p, &rep, at, l, Some(0)).expect("svg");
                assert!(s.starts_with("<svg") && s.ends_with("</svg>"));
                let panels = s.matches("data-c=").count() as u32;
                assert_eq!(panels, p.walls[at].cols * p.walls[at].rows);
            }
        }
    }

    #[test]
    fn data_layer_has_one_path_per_run_and_numbers() {
        let p = demo();
        let rep = analyze(&p);
        let s = map_svg(&p, &rep, 0, Layer::Data, None).unwrap();
        assert_eq!(
            s.matches("class=\"run\"").count(),
            rep.walls[&0].data_runs.len()
        );
        assert!(s.contains("R1"));
    }

    #[test]
    fn names_are_escaped() {
        let mut p = demo();
        p.processors[0].name = "<b>\"x\"&".into();
        let rep = analyze(&p);
        for at in 0..p.walls.len() {
            let s = map_svg(&p, &rep, at, Layer::Processors, None).unwrap();
            assert!(!s.contains("<b>"));
        }
    }

    #[test]
    fn data_layer_has_a_distro_strip_with_a_circle_per_port_cable() {
        let p = import_ledwall(SAMPLES[0].1).expect("sample").project;
        let rep = analyze(&p);
        let s = map_svg(&p, &rep, 0, Layer::Data, None).unwrap();
        assert!(s.contains("distro-strip"));
        let n = crate::schedule::cables(&p, &rep, &[0])
            .iter()
            .filter(|l| {
                l.kind == crate::WiringKind::Data
                    && l.medium == crate::lengths::CableMedium::Cat
                    && l.wall_index == Some(0)
                    && l.start.is_some()
            })
            .count();
        assert!(n > 0);
        assert_eq!(s.matches("<circle").count(), n);
        // Only the Data layer has it.
        assert!(!map_svg(&p, &rep, 0, Layer::Power, None).unwrap().contains("distro-strip"));
    }

    #[test]
    fn missing_wall_is_none() {
        let p = demo();
        let rep = analyze(&p);
        assert!(map_svg(&p, &rep, 99, Layer::Data, None).is_none());
    }
}
