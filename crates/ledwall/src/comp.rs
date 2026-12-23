//! The media-server composition: where each wall sits in the comp and the
//! output slices to hand the media server. Port of ledwalltool `Comp`
//! (MIT, Copyright (c) 2026 Sam Anderson); integer pixels only.

use crate::analysis::Report;
use crate::{Edge, LedProject, Wall};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

/// A wall's rectangle in the comp, in pixels from the top-left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompRect {
    pub wall: usize,
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
    /// `true` when placed by hand, `false` when laid out from the stage.
    pub placed: bool,
}

/// One slice for the media server's output mapping: a comp region and where it lands on an output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompSlice {
    pub wall: usize,
    pub feed: usize,
    pub tag: String,
    pub comp_x: i64,
    pub comp_y: i64,
    pub w: i64,
    pub h: i64,
    pub processor: Option<u32>,
    pub server: Option<u32>,
    /// 1-based output number on the media server.
    pub output: Option<usize>,
    /// Position on the media server's (mosaic) desktop.
    pub desktop_x: Option<i64>,
    pub desktop_y: Option<i64>,
    /// `false` when the input is not a mosaic media server: desktop X/Y are then only a layout position.
    pub on_mosaic: bool,
    pub output_x: i64,
    pub output_y: i64,
}

fn size(rep: &Report, wall: usize) -> (i64, i64) {
    rep.walls
        .get(&wall)
        .map_or((0, 0), |w| (w.res_w as i64, w.res_h as i64))
}

fn place(
    p: &LedProject,
    rep: &Report,
    wi: usize,
    x: i64,
    y: i64,
    seen: &mut BTreeSet<usize>,
    pos: &mut BTreeMap<usize, (i64, i64)>,
) {
    if !seen.insert(wi) {
        return;
    }
    let Some(wr) = rep.walls.get(&wi) else { return };
    pos.insert(wi, (x, y));
    for (ci, c) in p.walls.iter().enumerate() {
        let Some(a) = c.attach.filter(|a| a.parent == wi) else {
            continue;
        };
        let (cw, ch) = size(rep, ci);
        match a.edge {
            Edge::Top => place(
                p,
                rep,
                ci,
                x + i64::from(a.offset_cols) * i64::from(wr.spec.px_w),
                y - ch,
                seen,
                pos,
            ),
            Edge::Left | Edge::Right => {
                // Offset is a height above the parent's bottom; whole pixels, rounded to nearest.
                let h_um = wr.spec.height.um().max(1);
                let up = (a.offset.um() * i64::from(wr.spec.px_h) * 2 + h_um) / (2 * h_um);
                let nx = if a.edge == Edge::Right {
                    x + wr.res_w as i64
                } else {
                    x - cw
                };
                place(p, rep, ci, nx, y + wr.res_h as i64 - ch - up, seen, pos);
            }
        }
    }
}

/// Unrolled stage layout: walls with their headers above and wings beside them, groups left to right
/// in stage order, bottom-aligned, starting at 0,0.
pub fn stage_layout(p: &LedProject, rep: &Report) -> BTreeMap<usize, (i64, i64)> {
    let mut pos = BTreeMap::new();
    let mut roots: Vec<usize> = (0..p.walls.len())
        .filter(|&i| p.walls[i].attach.is_none_or(|a| a.parent >= p.walls.len()))
        .collect();
    roots.sort_by_key(|&i| p.walls[i].position[0]);
    let mut cursor = 0i64;
    let mut seen = BTreeSet::new();
    for root in roots {
        let mut group = BTreeMap::new();
        place(p, rep, root, 0, 0, &mut seen, &mut group);
        if group.is_empty() {
            continue;
        }
        let min_x = group.values().map(|v| v.0).min().unwrap_or(0);
        let max_x = group
            .iter()
            .map(|(k, v)| v.0 + size(rep, *k).0)
            .max()
            .unwrap_or(0);
        let max_y = group
            .iter()
            .map(|(k, v)| v.1 + size(rep, *k).1)
            .max()
            .unwrap_or(0);
        for (k, v) in group {
            pos.insert(k, (v.0 - min_x + cursor, v.1 - max_y));
        }
        cursor += max_x - min_x;
    }
    // Bottom-aligned groups share a baseline; shift so the tallest touches the top.
    let min_y = pos.values().map(|v| v.1).min().unwrap_or(0);
    for v in pos.values_mut() {
        v.1 -= min_y;
    }
    // Anything left (attachment cycles) goes to the right.
    for i in 0..p.walls.len() {
        if let std::collections::btree_map::Entry::Vacant(e) = pos.entry(i) {
            e.insert((cursor, 0));
            cursor += size(rep, i).0;
        }
    }
    pos
}

/// Every visible wall's rectangle in the comp.
pub fn rects(p: &LedProject, rep: &Report) -> Vec<CompRect> {
    let auto = stage_layout(p, rep);
    p.walls
        .iter()
        .enumerate()
        .filter_map(|(i, w): (usize, &Wall)| {
            let wr = rep.walls.get(&i)?;
            if w.comp.is_some_and(|c| c.hidden) {
                return None;
            }
            let pos = w
                .comp
                .map_or_else(|| auto.get(&i).copied().unwrap_or((0, 0)), |c| (c.x, c.y));
            Some(CompRect {
                wall: i,
                x: pos.0,
                y: pos.1,
                w: wr.res_w as i64,
                h: wr.res_h as i64,
                placed: w.comp.is_some(),
            })
        })
        .collect()
}

/// Smallest comp that holds every wall.
pub fn fit(rects: &[CompRect]) -> (i64, i64) {
    (
        rects.iter().map(|r| r.x + r.w).max().unwrap_or(1).max(1),
        rects.iter().map(|r| r.y + r.h).max().unwrap_or(1).max(1),
    )
}

/// Comp -> output slices, one per wall section (split walls give one slice per processor).
pub fn slices(p: &LedProject, rep: &Report) -> Vec<CompSlice> {
    let mut out = Vec::new();
    for r in rects(p, rep) {
        let (Some(w), Some(wr)) = (p.walls.get(r.wall), rep.walls.get(&r.wall)) else {
            continue;
        };
        for f in wr.feeds.iter().filter(|f| !f.is_empty()) {
            let proc = p.processor(f.processor);
            let server = proc.and_then(|pr| p.servers.iter().find(|s| Some(s.id) == pr.source));
            let cell = server.zip(proc).and_then(|(s, pr)| {
                rep.servers
                    .get(&s.id)?
                    .cells
                    .iter()
                    .find(|c| c.index == pr.source_output)
            });
            let dx = i64::from(f.cols.0) * i64::from(wr.spec.px_w);
            let dy = i64::from(w.rows - f.rows.1) * i64::from(wr.spec.px_h);
            out.push(CompSlice {
                wall: r.wall,
                feed: f.index,
                tag: f.tag.clone(),
                comp_x: r.x + dx,
                comp_y: r.y + dy,
                w: i64::from(f.col_count()) * i64::from(wr.spec.px_w),
                h: i64::from(f.row_count()) * i64::from(wr.spec.px_h),
                processor: proc.map(|pr| pr.id),
                server: server.map(|s| s.id),
                output: cell.map(|c| c.index + 1),
                desktop_x: cell.map(|c| c.x as i64 + f.canvas_x),
                desktop_y: cell.map(|c| c.y as i64 + f.canvas_y),
                on_mosaic: server.is_some_and(|s| s.uses_mosaic()),
                output_x: f.canvas_x,
                output_y: f.canvas_y,
            });
        }
    }
    out
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The comp as one SVG (1 unit = 1 pixel): the media server's composition outline, every wall's
/// rectangle with its name and size, and a dashed box for each output slice. The view is at least the
/// comp size and grows to hold walls placed outside it, so nothing is hidden silently.
pub fn comp_svg(p: &LedProject, rep: &Report) -> String {
    let rs = rects(p, rep);
    let (fw, fh) = fit(&rs);
    let (cw, ch) = (i64::from(p.comp.width), i64::from(p.comp.height));
    let (vw, vh) = (cw.max(fw), ch.max(fh));
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {vw} {vh}\" class=\"led-canvas led-comp\" role=\"img\">\n<rect width=\"{vw}\" height=\"{vh}\" fill=\"#0b0b0b\"/>\n<rect width=\"{cw}\" height=\"{ch}\" fill=\"#151515\" stroke=\"#888\" stroke-width=\"{sw}\"/>\n",
        sw = (vw / 400).max(2)
    );
    let fs = (vh / 40).max(16);
    for r in &rs {
        let Some(w) = p.walls.get(r.wall) else {
            continue;
        };
        let _ = writeln!(
            out,
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"#{}\" fill-opacity=\"0.45\" stroke=\"#fff\" stroke-width=\"{}\"/>",
            r.x,
            r.y,
            r.w,
            r.h,
            if w.color_hex.len() == 6 {
                &w.color_hex
            } else {
                "2585D8"
            },
            (vw / 600).max(1)
        );
        let _ = writeln!(
            out,
            "<text x=\"{}\" y=\"{}\" fill=\"#fff\" font-family=\"sans-serif\" font-size=\"{fs}\">{} {}\u{d7}{}</text>",
            r.x + fs / 2,
            r.y + fs * 3 / 2,
            esc(&w.name),
            r.w,
            r.h
        );
    }
    for s in slices(p, rep) {
        let _ = writeln!(
            out,
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"none\" stroke=\"#ffd24a\" stroke-dasharray=\"{d} {d}\" stroke-width=\"{}\"/>",
            s.comp_x,
            s.comp_y,
            s.w,
            s.h,
            (vw / 700).max(1),
            d = (vw / 200).max(4)
        );
    }
    out.push_str("</svg>\n");
    out
}
