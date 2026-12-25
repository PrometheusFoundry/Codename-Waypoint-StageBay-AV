//! Comp & Mask editing and drawings after ledwalltool's Comp & Mask screen (MIT, Copyright (c) 2026
//! Sam Anderson): panel-by-panel comp canvas, arrange, drag, the mask raster, the labelled template
//! and the slice list as CSV. Pure, integer pixels.

use crate::analysis::Report;
use crate::comp::{CompRect, fit, rects, slices, stage_layout};
use crate::{Cell, CompPlacement, LedProject};
use std::collections::BTreeMap;
use std::fmt::Write;

/// Common comp sizes offered by the Size menu.
pub const PRESETS: [(u32, u32); 9] = [
    (1920, 1080),
    (3840, 2160),
    (4096, 2160),
    (5760, 1080),
    (7680, 1080),
    (7680, 2160),
    (7680, 4320),
    (11520, 2160),
    (15360, 2160),
];

/// What the comp canvas shows.
#[derive(Clone, Copy, Debug, Default)]
pub struct SceneOpts {
    /// Wall names with size and position.
    pub labels: bool,
    /// `column.row` on every panel.
    pub panel_ids: bool,
    /// Wall drawn with a heavier outline.
    pub selected: Option<usize>,
    /// Screen drawn with a heavier outline.
    pub selected_screen: Option<usize>,
    /// Add a transparent `class="slot"` rectangle per wall for dragging, and show what lies
    /// outside the comp. Off for the exported template, which is cropped to the comp.
    pub interactive: bool,
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn colour(hex: &str) -> String {
    if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        format!("#{hex}")
    } else {
        "#2585d8".into()
    }
}

/// A custom screen's rectangle in the comp.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenRect {
    pub screen: usize,
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
}

/// Every visible screen: hand-placed ones where they were put, the rest side by side to the right of
/// the walls, top aligned.
pub fn screen_rects(p: &LedProject, rep: &Report) -> Vec<ScreenRect> {
    let mut cursor = if p.walls.is_empty() {
        0
    } else {
        fit(&rects(p, rep)).0
    };
    let mut out = Vec::new();
    for (i, sc) in p.screens.iter().enumerate() {
        if sc.comp.is_some_and(|c| c.hidden) {
            continue;
        }
        let (w, h) = (i64::from(sc.px_w), i64::from(sc.px_h));
        let (x, y) = sc.comp.map_or_else(
            || {
                let at = (cursor, 0);
                cursor += w;
                at
            },
            |c| (c.x, c.y),
        );
        out.push(ScreenRect {
            screen: i,
            x,
            y,
            w,
            h,
        });
    }
    out
}

/// Smallest comp that holds every wall and screen.
pub fn fit_all(p: &LedProject, rep: &Report) -> (i64, i64) {
    let (mut w, mut h) = if p.walls.is_empty() {
        (1, 1)
    } else {
        fit(&rects(p, rep))
    };
    for r in screen_rects(p, rep) {
        w = w.max(r.x + r.w);
        h = h.max(r.y + r.h);
    }
    (w, h)
}

/// Screens that reach outside the comp rectangle.
pub fn screens_outside(p: &LedProject, srs: &[ScreenRect]) -> Vec<usize> {
    let (cw, ch) = (i64::from(p.comp.width), i64::from(p.comp.height));
    srs.iter()
        .filter(|r| r.x < 0 || r.y < 0 || r.x + r.w > cw || r.y + r.h > ch)
        .map(|r| r.screen)
        .collect()
}

/// Walls that reach outside the comp rectangle.
pub fn outside(p: &LedProject, rs: &[CompRect]) -> Vec<usize> {
    let (cw, ch) = (i64::from(p.comp.width), i64::from(p.comp.height));
    rs.iter()
        .filter(|r| r.x < 0 || r.y < 0 || r.x + r.w > cw || r.y + r.h > ch)
        .map(|r| r.wall)
        .collect()
}

/// The comp panel by panel, in each wall's colour (checkered), with names, sizes and a blue comp
/// outline. `None` when no wall is visible.
pub fn scene_svg(p: &LedProject, rep: &Report, o: SceneOpts) -> Option<String> {
    let rs = rects(p, rep);
    let srs = screen_rects(p, rep);
    if rs.is_empty() && srs.is_empty() {
        return None;
    }
    let (cw, ch) = (i64::from(p.comp.width), i64::from(p.comp.height));
    let (fw, fh) = fit_all(p, rep);
    let min_x = rs
        .iter()
        .map(|r| r.x)
        .chain(srs.iter().map(|r| r.x))
        .min()
        .unwrap_or(0)
        .min(0);
    let min_y = rs
        .iter()
        .map(|r| r.y)
        .chain(srs.iter().map(|r| r.y))
        .min()
        .unwrap_or(0)
        .min(0);
    let (vx, vy, vw, vh) = if o.interactive {
        (min_x, min_y, cw.max(fw) - min_x, ch.max(fh) - min_y)
    } else {
        (0, 0, cw, ch)
    };
    let out = outside(p, &rs);
    let unit = (vw / 110).max(14);
    let mut s = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{vx} {vy} {vw} {vh}\" font-family=\"Source Sans 3, sans-serif\" data-cw=\"{cw}\" data-ch=\"{ch}\" data-vw=\"{vw}\" role=\"img\"><rect x=\"{vx}\" y=\"{vy}\" width=\"{vw}\" height=\"{vh}\" fill=\"#333\"/><rect width=\"{cw}\" height=\"{ch}\" fill=\"#0b0b0b\"/>"
    );
    for r in &rs {
        let (Some(w), Some(wr)) = (p.walls.get(r.wall), rep.walls.get(&r.wall)) else {
            continue;
        };
        let (pw, ph) = (
            i64::from(wr.spec.px_w).max(1),
            i64::from(wr.spec.px_h).max(1),
        );
        let col = colour(&w.color_hex);
        let _ = write!(s, "<g data-wall-group=\"{}\">", r.wall);
        for c in 0..w.cols {
            for row in 0..w.rows {
                if !w.is_enabled(Cell::new(c, row)) {
                    continue;
                }
                let x = r.x + i64::from(c) * pw;
                let y = r.y + i64::from(w.rows - 1 - row) * ph;
                let _ = write!(
                    s,
                    "<rect x=\"{x}\" y=\"{y}\" width=\"{pw}\" height=\"{ph}\" fill=\"{col}\" fill-opacity=\"{}\"/>",
                    if (c + row) % 2 == 0 { 0.85 } else { 0.6 }
                );
                if o.panel_ids && ph * 100 / vh.max(1) >= 3 {
                    let fs = (ph / 7).max(9);
                    let _ = write!(
                        s,
                        "<text x=\"{}\" y=\"{}\" font-size=\"{fs}\" fill=\"#fff\" fill-opacity=\"0.8\">{}.{}</text>",
                        x + 4,
                        y + fs + 2,
                        c + 1,
                        row + 1
                    );
                }
            }
        }
        if o.labels {
            let title = (r.h / 9).clamp(unit, unit * 3);
            let sub = (title * 11 / 20).max(10);
            let cx = r.x + r.w / 2;
            let cy = r.y + r.h / 2;
            let _ = write!(
                s,
                "<text x=\"{cx}\" y=\"{cy}\" font-size=\"{title}\" font-weight=\"700\" text-anchor=\"middle\" fill=\"#fff\" stroke=\"#000\" stroke-width=\"{}\" paint-order=\"stroke\">{}</text><text x=\"{cx}\" y=\"{}\" font-size=\"{sub}\" text-anchor=\"middle\" fill=\"#fff\" stroke=\"#000\" stroke-width=\"{}\" paint-order=\"stroke\">{}\u{d7}{} @ {},{}</text>",
                title / 8 + 1,
                esc(&w.name),
                cy + sub + 4,
                sub / 8 + 1,
                r.w,
                r.h,
                r.x,
                r.y
            );
        }
        s.push_str("</g>");
        if o.interactive {
            let bad = out.contains(&r.wall);
            let sel = o.selected == Some(r.wall);
            let _ = write!(
                s,
                "<rect class=\"slot\" data-wall=\"{}\" data-x=\"{}\" data-y=\"{}\" data-w=\"{}\" data-h=\"{}\" data-pw=\"{pw}\" data-ph=\"{ph}\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"#fff\" fill-opacity=\"0.001\" stroke=\"{}\" stroke-width=\"{}\"/>",
                r.wall,
                r.x,
                r.y,
                r.w,
                r.h,
                r.x,
                r.y,
                r.w,
                r.h,
                if bad { "#e5484d" } else { col.as_str() },
                (vw / 700).max(2) * if sel { 2 } else { 1 }
            );
        }
    }
    let s_out = screens_outside(p, &srs);
    for r in &srs {
        let Some(sc) = p.screens.get(r.screen) else {
            continue;
        };
        let _ = write!(
            s,
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"#d9d9d9\" fill-opacity=\"0.18\" stroke=\"#d9d9d9\" stroke-dasharray=\"{d} {d}\" stroke-width=\"{}\"/>",
            r.x,
            r.y,
            r.w,
            r.h,
            (vw / 700).max(2),
            d = (vw / 120).max(8)
        );
        if o.labels {
            let title = (r.h / 9).clamp(unit, unit * 3);
            let sub = (title * 11 / 20).max(10);
            let (ax, ay) = sc.aspect();
            let (cx, cy) = (r.x + r.w / 2, r.y + r.h / 2);
            let _ = write!(
                s,
                "<text x=\"{cx}\" y=\"{cy}\" font-size=\"{title}\" font-weight=\"700\" text-anchor=\"middle\" fill=\"#fff\" stroke=\"#000\" stroke-width=\"{}\" paint-order=\"stroke\">{}</text><text x=\"{cx}\" y=\"{}\" font-size=\"{sub}\" text-anchor=\"middle\" fill=\"#fff\" stroke=\"#000\" stroke-width=\"{}\" paint-order=\"stroke\">{}\u{d7}{} px \u{b7} {ax}:{ay} @ {},{}</text>",
                title / 8 + 1,
                esc(&sc.name),
                cy + sub + 4,
                sub / 8 + 1,
                r.w,
                r.h,
                r.x,
                r.y
            );
        }
        if o.interactive {
            let bad = s_out.contains(&r.screen);
            let sel = o.selected_screen == Some(r.screen);
            let _ = write!(
                s,
                "<rect class=\"slot\" data-screen=\"{}\" data-x=\"{}\" data-y=\"{}\" data-w=\"{}\" data-h=\"{}\" data-pw=\"1\" data-ph=\"1\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"#fff\" fill-opacity=\"0.001\" stroke=\"{}\" stroke-width=\"{}\"/>",
                r.screen,
                r.x,
                r.y,
                r.w,
                r.h,
                r.x,
                r.y,
                r.w,
                r.h,
                if bad { "#e5484d" } else { "#d9d9d9" },
                (vw / 700).max(2) * if sel { 2 } else { 1 }
            );
        }
    }
    let _ = write!(
        s,
        "<rect width=\"{cw}\" height=\"{ch}\" fill=\"none\" stroke=\"#2585d8\" stroke-width=\"{}\" pointer-events=\"none\"/></svg>",
        (vw / 500).max(2)
    );
    Some(s)
}

/// The mask as 8-bit grey+alpha pixels, top-left first, `(width, height, bytes)`: every LED panel is
/// transparent and everything else (unused area, cut-out cells, hidden walls) opaque black, with
/// hard edges. `None` when the comp is empty or larger than 20 000 px a side or 200 MP.
pub fn mask_pixels(p: &LedProject, rep: &Report) -> Option<(u32, u32, Vec<u8>)> {
    let (cw, ch) = (p.comp.width as usize, p.comp.height as usize);
    if cw == 0 || ch == 0 || cw > 20_000 || ch > 20_000 || cw * ch > 200_000_000 {
        return None;
    }
    let mut px = vec![0u8; cw * ch * 2];
    for pair in px.chunks_exact_mut(2) {
        pair[1] = 255;
    }
    for r in rects(p, rep) {
        let (Some(w), Some(wr)) = (p.walls.get(r.wall), rep.walls.get(&r.wall)) else {
            continue;
        };
        let (pw, ph) = (i64::from(wr.spec.px_w), i64::from(wr.spec.px_h));
        for c in 0..w.cols {
            for row in 0..w.rows {
                if !w.is_enabled(Cell::new(c, row)) {
                    continue;
                }
                let x0 = r.x + i64::from(c) * pw;
                let y0 = r.y + i64::from(w.rows - 1 - row) * ph;
                for y in y0.max(0)..(y0 + ph).min(ch as i64) {
                    for x in x0.max(0)..(x0 + pw).min(cw as i64) {
                        px[(y as usize * cw + x as usize) * 2 + 1] = 0;
                    }
                }
            }
        }
    }
    for r in screen_rects(p, rep) {
        for y in r.y.max(0)..(r.y + r.h).min(ch as i64) {
            for x in r.x.max(0)..(r.x + r.w).min(cw as i64) {
                px[(y as usize * cw + x as usize) * 2 + 1] = 0;
            }
        }
    }
    Some((cw as u32, ch as u32, px))
}

/// Pin every visible wall where it is now, so moving one does not shift the others.
pub fn freeze_layout(p: &mut LedProject, rep: &Report) {
    let srs = screen_rects(p, rep);
    for r in srs {
        if let Some(sc) = p.screens.get_mut(r.screen) {
            sc.comp = Some(CompPlacement {
                x: r.x,
                y: r.y,
                hidden: false,
            });
        }
    }
    let rs = rects(p, rep);
    for r in rs {
        if let Some(w) = p.walls.get_mut(r.wall) {
            w.comp = Some(CompPlacement {
                x: r.x,
                y: r.y,
                hidden: false,
            });
        }
    }
}

/// Reset to the unrolled stage layout (hidden walls stay hidden).
pub fn arrange_stage(p: &mut LedProject, rep: &Report) {
    for sc in &mut p.screens {
        if !sc.comp.is_some_and(|c| c.hidden) {
            sc.comp = None;
        }
    }
    let auto = stage_layout(p, rep);
    for (i, w) in p.walls.iter_mut().enumerate() {
        let hidden = w.comp.is_some_and(|c| c.hidden);
        w.comp = hidden.then(|| {
            let (x, y) = auto.get(&i).copied().unwrap_or((0, 0));
            CompPlacement { x, y, hidden: true }
        });
    }
}

/// Place each wall where it lands on its input's output (or mosaic desktop). Walls with no input keep
/// their position. Returns how many walls moved.
pub fn arrange_match_input(p: &mut LedProject, rep: &Report) -> usize {
    let rs = rects(p, rep);
    let mut target: BTreeMap<usize, (i64, i64)> = BTreeMap::new();
    for s in slices(p, rep) {
        let (Some(dx), Some(dy), Some(r)) = (
            s.desktop_x,
            s.desktop_y,
            rs.iter().find(|r| r.wall == s.wall),
        ) else {
            continue;
        };
        target
            .entry(s.wall)
            .or_insert((dx - (s.comp_x - r.x), dy - (s.comp_y - r.y)));
    }
    freeze_layout(p, rep);
    let mut moved = 0;
    for (i, (x, y)) in target {
        if let Some(c) = p.walls.get_mut(i).and_then(|w| w.comp.as_mut()) {
            if (c.x, c.y) != (x, y) {
                moved += 1;
            }
            c.x = x;
            c.y = y;
        }
    }
    moved
}

/// Round to the nearest multiple of `step` (unchanged for a step of 0).
pub fn snap_to(v: i64, step: i64) -> i64 {
    snap_step(v, step)
}

fn snap_step(v: i64, step: i64) -> i64 {
    if step <= 0 {
        v
    } else {
        (v + step.div_euclid(2)).div_euclid(step) * step
    }
}

/// Move one wall in the comp; with `snap` it lands on its own panel grid. Pins the other walls first.
/// Returns `false` for an unknown or hidden wall.
pub fn move_wall(
    p: &mut LedProject,
    rep: &Report,
    wall: usize,
    x: i64,
    y: i64,
    snap: bool,
) -> bool {
    let Some(wr) = rep.walls.get(&wall) else {
        return false;
    };
    if !rects(p, rep).iter().any(|r| r.wall == wall) {
        return false;
    }
    freeze_layout(p, rep);
    let (x, y) = if snap {
        (
            snap_step(x, i64::from(wr.spec.px_w)),
            snap_step(y, i64::from(wr.spec.px_h)),
        )
    } else {
        (x, y)
    };
    if let Some(c) = p.walls.get_mut(wall).and_then(|w| w.comp.as_mut()) {
        c.x = x;
        c.y = y;
    }
    true
}

/// Show or hide a wall in the comp, pinning the layout first.
pub fn set_visible(p: &mut LedProject, rep: &Report, wall: usize, visible: bool) {
    freeze_layout(p, rep);
    let auto = stage_layout(p, rep);
    if let Some(w) = p.walls.get_mut(wall) {
        let (x, y) = w.comp.map_or_else(
            || auto.get(&wall).copied().unwrap_or((0, 0)),
            |c| (c.x, c.y),
        );
        w.comp = Some(CompPlacement {
            x,
            y,
            hidden: !visible,
        });
    }
}

/// Move one screen in the comp. Pins the other walls and screens first. `false` for an unknown or
/// hidden screen.
pub fn move_screen(p: &mut LedProject, rep: &Report, screen: usize, x: i64, y: i64) -> bool {
    if !screen_rects(p, rep).iter().any(|r| r.screen == screen) {
        return false;
    }
    freeze_layout(p, rep);
    if let Some(c) = p.screens.get_mut(screen).and_then(|s| s.comp.as_mut()) {
        c.x = x;
        c.y = y;
    }
    true
}

/// Show or hide a screen in the comp, pinning the layout first.
pub fn set_screen_visible(p: &mut LedProject, rep: &Report, screen: usize, visible: bool) {
    freeze_layout(p, rep);
    if let Some(sc) = p.screens.get_mut(screen) {
        let (x, y) = sc.comp.map_or((0, 0), |c| (c.x, c.y));
        sc.comp = Some(CompPlacement {
            x,
            y,
            hidden: !visible,
        });
    }
}

fn q(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// The output slices as CSV, the numbers for a media server's output mapping.
pub fn slices_csv(p: &LedProject, rep: &Report) -> String {
    let mut s = String::from(
        "Slice,Comp X,Comp Y,Width,Height,Processor,Server,Output,Output X,Output Y,Desktop X,Desktop Y\n",
    );
    for sl in slices(p, rep) {
        let wall = p.walls.get(sl.wall).map_or("", |w| w.name.as_str());
        let name = if sl.tag.is_empty() {
            wall.to_string()
        } else {
            format!("{wall} {}", sl.tag)
        };
        let proc = sl
            .processor
            .and_then(|id| p.processor(Some(id)))
            .map_or("", |x| x.name.as_str());
        let srv = sl
            .server
            .and_then(|id| p.servers.iter().find(|x| x.id == id))
            .map_or("", |x| x.name.as_str());
        let opt = |v: Option<i64>| v.map(|n| n.to_string()).unwrap_or_default();
        let _ = writeln!(
            s,
            "{},{},{},{},{},{},{},{},{},{},{},{}",
            q(&name),
            sl.comp_x,
            sl.comp_y,
            sl.w,
            sl.h,
            q(proc),
            q(srv),
            sl.output.map(|o| o.to_string()).unwrap_or_default(),
            sl.output_x,
            sl.output_y,
            opt(sl.desktop_x),
            opt(sl.desktop_y)
        );
    }
    for r in screen_rects(p, rep) {
        let name = p.screens.get(r.screen).map_or("", |x| x.name.as_str());
        let _ = writeln!(s, "{},{},{},{},{},,,,,,,", q(name), r.x, r.y, r.w, r.h);
    }
    s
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
    fn scene_draws_every_panel_and_one_slot_per_visible_wall() {
        let p = demo();
        let rep = analyze(&p);
        let svg = scene_svg(
            &p,
            &rep,
            SceneOpts {
                labels: true,
                panel_ids: true,
                selected: Some(0),
                selected_screen: None,
                interactive: true,
            },
        )
        .expect("svg");
        assert_eq!(svg.matches("class=\"slot\"").count(), p.walls.len());
        assert!(svg.matches("<rect").count() > 388);
        assert!(svg.contains("IMAG Left"));
        let tpl = scene_svg(
            &p,
            &rep,
            SceneOpts {
                labels: true,
                ..Default::default()
            },
        )
        .expect("svg");
        assert!(!tpl.contains("class=\"slot\""));
    }

    #[test]
    fn mask_is_transparent_over_panels_and_black_elsewhere() {
        let mut p = demo();
        let rep = analyze(&p);
        let (w, h, px) = mask_pixels(&p, &rep).expect("mask");
        assert_eq!(px.len(), (w * h * 2) as usize);
        let r = rects(&p, &rep)[0].clone();
        let at = |x: i64, y: i64| px[((y as usize) * w as usize + x as usize) * 2 + 1];
        assert_eq!(at(r.x + 1, r.y + 1), 0);
        let transparent = px.chunks_exact(2).filter(|c| c[1] == 0).count() as i64;
        let covered: i64 = rects(&p, &rep).iter().map(|r| r.w * r.h).sum();
        assert!(transparent <= covered && transparent > 0);
        // A hidden wall is black.
        set_visible(&mut p, &rep, r.wall, false);
        let (_, _, px2) = mask_pixels(&p, &rep).expect("mask");
        assert_eq!(
            px2[((r.y as usize) * w as usize + r.x as usize) * 2 + 1],
            255
        );
    }

    #[test]
    fn move_snaps_to_the_panel_grid_and_pins_the_other_walls() {
        let mut p = demo();
        let rep = analyze(&p);
        let before = rects(&p, &rep);
        let pw = i64::from(rep.walls[&0].spec.px_w);
        assert!(move_wall(&mut p, &rep, 0, 3 * pw + 40, 5, true));
        let after = rects(&p, &rep);
        let a = after.iter().find(|r| r.wall == 0).expect("moved");
        assert_eq!((a.x, a.y), (3 * pw, 0));
        for b in before.iter().filter(|r| r.wall != 0) {
            let n = after.iter().find(|r| r.wall == b.wall).expect("kept");
            assert_eq!((n.x, n.y), (b.x, b.y));
        }
        assert!(!move_wall(&mut p, &rep, 99, 0, 0, true));
        arrange_stage(&mut p, &rep);
        assert!(p.walls.iter().all(|w| w.comp.is_none()));
    }

    #[test]
    fn match_input_uses_the_desktop_position_and_csv_is_escaped() {
        let mut p = demo();
        let rep = analyze(&p);
        arrange_match_input(&mut p, &rep);
        let rep2 = analyze(&p);
        let mut seen = std::collections::BTreeSet::new();
        for s in slices(&p, &rep2) {
            if let (true, Some(dx), Some(dy)) = (seen.insert(s.wall), s.desktop_x, s.desktop_y) {
                assert_eq!((s.comp_x, s.comp_y), (dx, dy));
            }
        }
        p.walls[0].name = "A, \"B\"".into();
        let csv = slices_csv(&p, &analyze(&p));
        assert!(csv.starts_with("Slice,Comp X"));
        assert!(csv.contains("\"A, \"\"B\"\"\""));
        assert_eq!(csv.lines().count(), 1 + slices(&p, &analyze(&p)).len());
    }

    #[test]
    fn a_custom_screen_sits_beside_the_walls_can_move_and_is_exported() {
        use crate::screen::Screen;
        use cablepath_domain::Length;
        let mut p = demo();
        let rep = analyze(&p);
        let mm = |v| Length::from_mm(v).expect("fits");
        p.screens
            .push(Screen::new("Main, 16:9", mm(6000), mm(3375), 1920, 1080).expect("screen"));
        let walls_w = fit(&rects(&p, &rep)).0;
        let srs = screen_rects(&p, &rep);
        assert_eq!(
            (srs[0].x, srs[0].y, srs[0].w, srs[0].h),
            (walls_w, 0, 1920, 1080)
        );
        assert_eq!(fit_all(&p, &rep).0, walls_w + 1920);
        let svg = scene_svg(
            &p,
            &rep,
            SceneOpts {
                labels: true,
                interactive: true,
                ..Default::default()
            },
        )
        .expect("svg");
        assert!(svg.contains("data-screen=\"0\""));
        assert!(svg.contains("1920\u{d7}1080 px"));
        let (w, _, px) = mask_pixels(&p, &rep).expect("mask");
        let _ = w;
        // Outside the comp (8448 wide) so the mask is unchanged by it.
        assert_eq!(screens_outside(&p, &srs), vec![0]);
        assert!(px.len() > 0);
        assert!(move_screen(&mut p, &rep, 0, 100, 50));
        assert_eq!(
            screen_rects(&p, &rep)
                .iter()
                .map(|r| (r.x, r.y))
                .collect::<Vec<_>>(),
            vec![(100, 50)]
        );
        set_screen_visible(&mut p, &rep, 0, false);
        assert!(screen_rects(&p, &rep).is_empty());
        set_screen_visible(&mut p, &rep, 0, true);
        let csv = slices_csv(&p, &rep);
        assert!(
            csv.lines()
                .last()
                .expect("row")
                .starts_with("\"Main, 16:9\",100,50,1920,1080")
        );
        arrange_stage(&mut p, &rep);
        assert!(p.screens[0].comp.is_none());
        assert!(!move_screen(&mut p, &rep, 9, 0, 0));
    }
}
