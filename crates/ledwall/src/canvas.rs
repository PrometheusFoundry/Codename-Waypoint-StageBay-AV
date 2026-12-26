//! The Processor Map: each wall (or piece of a split wall) as a window on a processor's input
//! canvas, drawn panel by panel, moved by hand or packed automatically. Laid out after
//! ledwalltool's Processor Map (MIT, samandrsn/ledwalltool). Pure; sizes are in input pixels.

use crate::analysis::Report;
use crate::{Cell, LedProject, Wall};
use std::fmt::Write;

impl Wall {
    /// Place feed `feed` (0 = the wall's own processor, then one per zone) at canvas `x`,`y`.
    /// Returns false when the feed does not exist. Positions are never negative.
    pub fn set_canvas(&mut self, feed: usize, x: i64, y: i64) -> bool {
        let (x, y) = (x.max(0), y.max(0));
        if feed == 0 {
            self.canvas_x = x;
            self.canvas_y = y;
            return true;
        }
        let Some(zone) = self.feeds().get(feed).and_then(|f| f.zone) else {
            return false;
        };
        match self.zones.iter_mut().find(|z| z.id == zone) {
            Some(z) => {
                z.canvas_x = x;
                z.canvas_y = y;
                true
            }
            None => false,
        }
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Snap a canvas position to the panel grid of a wall whose panels are `pw` x `ph` pixels.
pub fn snap(x: i64, y: i64, pw: u32, ph: u32) -> (i64, i64) {
    let s = |v: i64, g: u32| {
        let g = i64::from(g.max(1));
        (v as f64 / g as f64).round() as i64 * g
    };
    (s(x, pw).max(0), s(y, ph).max(0))
}

/// Shelf packing, biggest window first: each goes at the lowest spot, then leftmost, that
/// starts at x = 0 or at the right edge of a window already placed; a spot that does not fit
/// the canvas is only used when nothing fits. Returns (wall, feed, x, y) for every window of
/// the processor. Nothing is resized or dropped.
pub fn auto_pack(p: &LedProject, rep: &Report, processor_id: u32) -> Vec<(usize, usize, i64, i64)> {
    let (Some(pr), Some(r)) = (
        p.processors.iter().find(|x| x.id == processor_id),
        rep.processors.get(&processor_id),
    ) else {
        return Vec::new();
    };
    let mut items: Vec<_> = r.slots.iter().collect();
    items.sort_by(|a, b| (b.w * b.h).cmp(&(a.w * a.h)));
    let mut placed: Vec<(i64, i64, i64, i64)> = Vec::new();
    let mut out = Vec::new();
    for s in items {
        let (w, h) = (s.w as i64, s.h as i64);
        let mut xs = vec![0i64];
        xs.extend(placed.iter().map(|q| q.0 + q.2));
        let mut best: Option<(i64, i64, i64)> = None;
        for x in xs {
            let y = placed
                .iter()
                .filter(|q| q.0 < x + w && x < q.0 + q.2)
                .map(|q| q.1 + q.3)
                .max()
                .unwrap_or(0);
            let fits = x + w <= i64::from(pr.input_w) && y + h <= i64::from(pr.input_h);
            let score = if fits { 0 } else { 1_000_000_000 } + y * 100_000 + x;
            if best.is_none_or(|b| score < b.0) {
                best = Some((score, x, y));
            }
        }
        let (_, x, y) = best.unwrap_or((0, 0, 0));
        placed.push((x, y, w, h));
        out.push((s.wall, s.feed, x, y));
    }
    out
}

/// Apply [`auto_pack`] to the project.
pub fn apply_auto_pack(p: &mut LedProject, rep: &Report, processor_id: u32) {
    for (wall, feed, x, y) in auto_pack(p, rep, processor_id) {
        if let Some(w) = p.walls.get_mut(wall) {
            w.set_canvas(feed, x, y);
        }
    }
}

/// Put one wall's windows on the canvases of the processors that drive it without moving anything
/// else: each goes at the lowest, then leftmost, free spot that starts at x = 0 or at the right edge
/// of a window already there. `rep` must come from the project with the wall already added.
pub fn place_wall(p: &mut LedProject, rep: &Report, wall: usize) {
    let Some(ids) = p.walls.get(wall).map(Wall::processor_ids) else {
        return;
    };
    for pid in ids {
        let (Some(pr), Some(r)) = (
            p.processors.iter().find(|x| x.id == pid),
            rep.processors.get(&pid),
        ) else {
            continue;
        };
        let mut placed: Vec<(i64, i64, i64, i64)> = r
            .slots
            .iter()
            .filter(|s| s.wall != wall)
            .map(|s| (s.x, s.y, s.w as i64, s.h as i64))
            .collect();
        let mut moves = Vec::new();
        for s in r.slots.iter().filter(|s| s.wall == wall) {
            let (w, h) = (s.w as i64, s.h as i64);
            let mut xs = vec![0i64];
            xs.extend(placed.iter().map(|q| q.0 + q.2));
            let mut best: Option<(i64, i64, i64)> = None;
            for x in xs {
                let y = placed
                    .iter()
                    .filter(|q| q.0 < x + w && x < q.0 + q.2)
                    .map(|q| q.1 + q.3)
                    .max()
                    .unwrap_or(0);
                let fits = x + w <= i64::from(pr.input_w) && y + h <= i64::from(pr.input_h);
                let score = if fits { 0 } else { 1_000_000_000 } + y * 100_000 + x;
                if best.is_none_or(|b| score < b.0) {
                    best = Some((score, x, y));
                }
            }
            let (_, x, y) = best.unwrap_or((0, 0, 0));
            placed.push((x, y, w, h));
            moves.push((s.feed, x, y));
        }
        if let Some(w) = p.walls.get_mut(wall) {
            for (feed, x, y) in moves {
                w.set_canvas(feed, x, y);
            }
        }
    }
}

/// The input canvas of one processor, panel by panel. Every window also gets a transparent
/// `class="slot"` rectangle carrying `data-wall`, `data-feed`, `data-x`, `data-y`, `data-w` and
/// `data-h` so a page can drag it. `None` for an unknown processor.
pub fn canvas_map_svg(p: &LedProject, rep: &Report, processor_id: u32) -> Option<String> {
    let pr = p.processors.iter().find(|x| x.id == processor_id)?;
    let r = rep.processors.get(&processor_id)?;
    let (cw, ch) = (pr.input_w.max(1), pr.input_h.max(1));
    let mut o = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {cw} {ch}\" font-family=\"Source Sans 3, sans-serif\" data-w=\"{cw}\" data-h=\"{ch}\"><rect width=\"{cw}\" height=\"{ch}\" fill=\"#000\"/>"
    );
    for s in &r.slots {
        let (Some(w), Some(wr)) = (p.walls.get(s.wall), rep.walls.get(&s.wall)) else {
            continue;
        };
        let Some(f) = wr.feeds.get(s.feed) else {
            continue;
        };
        let (pw, ph) = (i64::from(wr.spec.px_w), i64::from(wr.spec.px_h));
        let colour = format!("#{}", esc(&w.color_hex));
        for c in f.cols.0..f.cols.1 {
            for row in f.rows.0..f.rows.1 {
                let cell = Cell::new(c, row);
                if !f.cells.contains(&cell) || !w.is_enabled(cell) {
                    continue;
                }
                let x = s.x + i64::from(c - f.cols.0) * pw;
                let y = s.y + i64::from(f.rows.1 - 1 - row) * ph;
                let odd = (c + row) % 2 == 0;
                let _ = write!(
                    o,
                    "<rect x=\"{x}\" y=\"{y}\" width=\"{pw}\" height=\"{ph}\" fill=\"{colour}\" fill-opacity=\"{}\" stroke=\"#fff\" stroke-opacity=\"0.9\" stroke-width=\"{}\"/>",
                    if odd { 0.85 } else { 0.6 },
                    (ph / 96).max(1)
                );
                if pw >= 48 {
                    let _ = write!(
                        o,
                        "<text x=\"{}\" y=\"{}\" font-size=\"{}\" fill=\"#fff\">{}.{}</text>",
                        x + 4,
                        y + (ph / 7).max(9) + 2,
                        (ph / 7).max(9),
                        c + 1,
                        row + 1
                    );
                }
            }
        }
        let size = (s.h as i64 / 8).clamp(14, 64);
        let title = if s.tag.is_empty() {
            esc(&w.name)
        } else {
            format!("{} {}", esc(&w.name), esc(&s.tag))
        };
        let _ = write!(
            o,
            "<text x=\"{}\" y=\"{}\" font-size=\"{size}\" font-weight=\"700\" text-anchor=\"middle\" fill=\"#fff\" stroke=\"#000\" stroke-width=\"{}\" paint-order=\"stroke\" pointer-events=\"none\">{title}  {}\u{d7}{}</text><rect class=\"slot\" data-wall=\"{}\" data-feed=\"{}\" data-x=\"{}\" data-y=\"{}\" data-w=\"{}\" data-h=\"{}\" data-pw=\"{}\" data-ph=\"{}\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"#fff\" fill-opacity=\"0.001\" stroke=\"{colour}\" stroke-width=\"{}\"/>",
            s.x + s.w as i64 / 2,
            s.y + s.h as i64 / 2,
            size / 8 + 1,
            s.w,
            s.h,
            s.wall,
            s.feed,
            s.x,
            s.y,
            s.w,
            s.h,
            pw,
            ph,
            s.x,
            s.y,
            s.w,
            s.h,
            (ch / 300).max(2)
        );
    }
    o.push_str("</svg>");
    Some(o)
}

/// A media server's mosaic desktop: one block per output with the processors it feeds.
/// `None` for an unknown server or one that is not a mosaic.
pub fn mosaic_svg(p: &LedProject, rep: &Report, server_id: u32) -> Option<String> {
    let srv = p.servers.iter().find(|s| s.id == server_id)?;
    let r = rep.servers.get(&server_id)?;
    if r.cells.is_empty() {
        return None;
    }
    let (w, h) = (r.canvas_w.max(1), r.canvas_h.max(1));
    let size = (w / 70).clamp(24, 300);
    let mut o = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" font-family=\"Source Sans 3, sans-serif\" data-server=\"{}\">",
        srv.id
    );
    for c in &r.cells {
        let feeds: Vec<String> = r
            .feeds
            .get(&c.index)
            .map(|ids| {
                ids.iter()
                    .filter_map(|id| p.processors.iter().find(|x| x.id == *id))
                    .map(|x| esc(&x.name))
                    .collect()
            })
            .unwrap_or_default();
        let used = !feeds.is_empty();
        let _ = write!(
            o,
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"{}\" fill-opacity=\"0.25\" stroke=\"{}\" stroke-width=\"{}\"/><text x=\"{}\" y=\"{}\" font-size=\"{size}\" font-weight=\"600\" fill=\"#fff\">Out {} \u{b7} {}\u{d7}{}</text><text x=\"{}\" y=\"{}\" font-size=\"{}\" fill=\"#fff\" fill-opacity=\"{}\">{}</text>",
            c.x,
            c.y,
            c.w,
            c.h,
            size / 4,
            if used { "#2585d8" } else { "#ffffff" },
            if used { "#2585d8" } else { "#888888" },
            (h / 500).max(2),
            c.x + size / 2,
            c.y + size * 3 / 2,
            c.index + 1,
            c.w,
            c.h,
            c.x + size / 2,
            c.y + size * 3,
            size * 4 / 5,
            if used { 1.0 } else { 0.5 },
            if used {
                feeds.join(", ")
            } else {
                "\u{2014}".to_string()
            }
        );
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
    fn snap_rounds_to_the_panel_grid_and_never_goes_negative() {
        assert_eq!(snap(250, 130, 192, 192), (192, 192));
        assert_eq!(snap(-500, -9, 192, 192), (0, 0));
        assert_eq!(snap(7, 7, 0, 0), (7, 7));
    }

    #[test]
    fn set_canvas_moves_the_main_feed_and_a_zone() {
        let mut p = demo();
        let split = p
            .walls
            .iter()
            .position(|w| w.feeds().len() > 1)
            .expect("demo has a split wall");
        assert!(p.walls[split].set_canvas(0, 384, 192));
        assert_eq!(
            (p.walls[split].canvas_x, p.walls[split].canvas_y),
            (384, 192)
        );
        assert!(p.walls[split].set_canvas(1, 96, 48));
        assert!(
            p.walls[split]
                .zones
                .iter()
                .any(|z| (z.canvas_x, z.canvas_y) == (96, 48))
        );
        assert!(!p.walls[split].set_canvas(9, 1, 1));
    }

    #[test]
    fn auto_pack_places_every_window_without_overlap() {
        let mut p = demo();
        let rep = analyze(&p);
        let pid = *rep
            .processors
            .iter()
            .max_by_key(|(_, r)| r.slots.len())
            .map(|(id, _)| id)
            .unwrap();
        apply_auto_pack(&mut p, &rep, pid);
        let rep = analyze(&p);
        let s = &rep.processors[&pid].slots;
        for (i, a) in s.iter().enumerate() {
            for b in &s[i + 1..] {
                let apart = a.x + a.w as i64 <= b.x
                    || b.x + b.w as i64 <= a.x
                    || a.y + a.h as i64 <= b.y
                    || b.y + b.h as i64 <= a.y;
                assert!(apart, "{a:?} overlaps {b:?}");
            }
        }
    }

    #[test]
    fn canvas_map_has_one_slot_per_window_and_escapes_names() {
        let mut p = demo();
        p.walls[0].name = "<x>".into();
        let rep = analyze(&p);
        for (id, r) in &rep.processors {
            let svg = canvas_map_svg(&p, &rep, *id).unwrap();
            assert_eq!(svg.matches("class=\"slot\"").count(), r.slots.len());
            assert!(!svg.contains("<x>"));
        }
        assert!(canvas_map_svg(&p, &rep, 999).is_none());
        let srv = p.servers[0].id;
        assert!(mosaic_svg(&p, &rep, srv).unwrap().contains("Out 1"));
        assert!(mosaic_svg(&p, &rep, 999).is_none());
    }
}
