//! 3D view of the set as an SVG: every panel (curved and angled walls included), the gear, and the
//! data and power runs through the panels, seen from an orbit camera. Pure text output, no WebGL and
//! no network. Port of the idea of ledwalltool's 3D view (MIT, Copyright (c) 2026 Sam Anderson); the
//! projection is this repository's own. Walls face +Z, Y is up, units are metres inside, micrometres
//! at the edges.

use crate::analysis::Report;
use crate::equipment::{self, RUN_COLORS};
use crate::geometry::{self, Frame, Vec3, from_um};
use crate::{Cell, LedProject};
use std::fmt::Write;

/// Above this many panels, walls are drawn as one strip per column so the SVG stays light.
pub const DETAIL_PANEL_LIMIT: usize = 12_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Camera {
    /// Turn around the vertical axis, thousandths of a degree. 0 looks at the front of the set (from +Z).
    pub azimuth_mdeg: i32,
    /// Height above the horizon, thousandths of a degree, kept within +/-89.
    pub elevation_mdeg: i32,
    /// 1000 = fit the whole set; larger zooms in.
    pub zoom_permille: u32,
}

impl Default for Camera {
    fn default() -> Self {
        Camera {
            azimuth_mdeg: 30_000,
            elevation_mdeg: 20_000,
            zoom_permille: 1000,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layers {
    pub gear: bool,
    pub data: bool,
    pub power: bool,
}

impl Default for Layers {
    fn default() -> Self {
        Layers {
            gear: true,
            data: true,
            power: false,
        }
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Orbit rotation: first about Y by the azimuth, then about X by the elevation.
fn view_rot(cam: Camera) -> Frame {
    let el = f64::from(cam.elevation_mdeg.clamp(-89_000, 89_000));
    Frame::rot_x(-el).mul(&Frame::rot_y(-f64::from(cam.azimuth_mdeg)))
}

struct Poly {
    pts: Vec<Vec3>,
    fill: String,
    opacity: f64,
}

fn darken(hex: &str, f: f64) -> String {
    let h = hex.trim_start_matches('#');
    let ch = |i: usize| {
        let v = u8::from_str_radix(h.get(i..i + 2).unwrap_or("80"), 16).unwrap_or(128);
        (f64::from(v) * f).round().clamp(0.0, 255.0) as u8
    };
    format!("#{:02X}{:02X}{:02X}", ch(0), ch(2), ch(4))
}

fn wall_polys(p: &LedProject, out: &mut Vec<Poly>) {
    let geo = geometry::compute(p);
    let total: usize = p
        .walls
        .iter()
        .map(|w| (w.cols as usize) * (w.rows as usize))
        .sum();
    for (wi, w) in p.walls.iter().enumerate() {
        let Some(Some(g)) = geo.get(wi) else { continue };
        let hex = if w.color_hex.len() == 6 {
            w.color_hex.as_str()
        } else {
            "2585D8"
        };
        let quad = |c: u32, r0: u32, r1: u32| -> Vec<Vec3> {
            let (a, b) = (g.panel(c, r0), g.panel(c, r1.saturating_sub(1)));
            vec![
                a.apply([0.0, 0.0, 0.0]),
                a.apply([g.size.w, 0.0, 0.0]),
                b.apply([g.size.w, g.size.h, 0.0]),
                b.apply([0.0, g.size.h, 0.0]),
            ]
        };
        if total > DETAIL_PANEL_LIMIT {
            for c in 0..w.cols {
                if (0..w.rows).any(|r| w.is_enabled(Cell::new(c, r))) {
                    out.push(Poly {
                        pts: quad(c, 0, w.rows),
                        fill: darken(hex, if c % 2 == 0 { 0.9 } else { 0.7 }),
                        opacity: 0.95,
                    });
                }
            }
            continue;
        }
        for c in 0..w.cols {
            for r in 0..w.rows {
                if !w.is_enabled(Cell::new(c, r)) {
                    continue;
                }
                out.push(Poly {
                    pts: quad(c, r, r + 1),
                    fill: darken(hex, if (c + r) % 2 == 0 { 0.9 } else { 0.7 }),
                    opacity: 0.95,
                });
            }
        }
    }
}

fn box_polys(item: &equipment::PlacedEquipment, out: &mut Vec<Poly>) {
    let size = [
        item.size[0] as f64 / 1e6,
        item.size[1] as f64 / 1e6,
        item.size[2] as f64 / 1e6,
    ];
    let pos = from_um(item.item.position);
    let f =
        Frame::translate(pos[0], pos[1], pos[2]).mul(&Frame::rot_y(f64::from(item.item.yaw_mdeg)));
    let (hx, hz) = (size[0] / 2.0, size[2] / 2.0);
    let c = |x: f64, y: f64, z: f64| f.apply([x, y, z]);
    let corners = [
        c(-hx, 0.0, -hz),
        c(hx, 0.0, -hz),
        c(hx, 0.0, hz),
        c(-hx, 0.0, hz),
        c(-hx, size[1], -hz),
        c(hx, size[1], -hz),
        c(hx, size[1], hz),
        c(-hx, size[1], hz),
    ];
    let faces: [([usize; 4], f64); 6] = [
        ([0, 1, 2, 3], 0.5),
        ([4, 5, 6, 7], 1.0),
        ([0, 1, 5, 4], 0.7),
        ([2, 3, 7, 6], 0.8),
        ([0, 3, 7, 4], 0.6),
        ([1, 2, 6, 5], 0.75),
    ];
    for (idx, shade) in faces {
        out.push(Poly {
            pts: idx.iter().map(|&i| corners[i]).collect(),
            fill: darken(item.color_hex, shade),
            opacity: 1.0,
        });
    }
}

/// The set from `cam`. Returns an SVG document (viewBox 1000 x 640). Panels and gear are sorted far to
/// near; run paths are drawn on top so they stay readable.
pub fn scene_svg(p: &LedProject, rep: &Report, cam: Camera, layers: Layers) -> String {
    let mut polys = Vec::new();
    wall_polys(p, &mut polys);
    if layers.gear {
        for it in equipment::resolve(p, rep) {
            box_polys(&it, &mut polys);
        }
    }
    // Run paths through each panel's rear.
    let geo = geometry::compute(p);
    let mut paths: Vec<(String, Vec<Vec3>)> = Vec::new();
    let mut add = |hex: &str, cells: &[Cell], wi: usize| {
        if let Some(Some(g)) = geo.get(wi) {
            let pts: Vec<Vec3> = cells.iter().map(|c| g.rear_point(c.c, c.r)).collect();
            if pts.len() > 1 {
                paths.push((hex.to_string(), pts));
            }
        }
    };
    for (wi, wr) in rep.walls.iter().map(|(i, r)| (*i, r)) {
        if layers.data {
            for r in &wr.data_runs {
                add(
                    RUN_COLORS[r.port_index as usize % RUN_COLORS.len()],
                    &r.cells,
                    wi,
                );
            }
        }
        if layers.power {
            for (i, r) in wr.power_runs.iter().enumerate() {
                add(RUN_COLORS[(i + 10) % RUN_COLORS.len()], &r.cells, wi);
            }
        }
    }

    let rot = view_rot(cam);
    // Centre on the middle of everything drawn.
    let all = polys
        .iter()
        .flat_map(|q| q.pts.iter())
        .chain(paths.iter().flat_map(|(_, v)| v.iter()));
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for v in all {
        for k in 0..3 {
            lo[k] = lo[k].min(v[k]);
            hi[k] = hi[k].max(v[k]);
        }
    }
    if lo[0] > hi[0] {
        return "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 1000 640\" class=\"led-3d\" role=\"img\"></svg>\n".into();
    }
    let mid = [
        (lo[0] + hi[0]) / 2.0,
        (lo[1] + hi[1]) / 2.0,
        (lo[2] + hi[2]) / 2.0,
    ];
    let radius = ((hi[0] - lo[0]).powi(2) + (hi[1] - lo[1]).powi(2) + (hi[2] - lo[2]).powi(2))
        .sqrt()
        .max(0.5)
        / 2.0;
    let to_cam = |v: Vec3| -> Vec3 { rot.apply([v[0] - mid[0], v[1] - mid[1], v[2] - mid[2]]) };
    // Camera sits `dist` in front of the centre (looking down -Z after rotation); perspective divide.
    let dist = radius * 4.0;
    let proj = |v: Vec3| -> (f64, f64, f64) {
        let c = to_cam(v);
        let d = (dist - c[2]).max(radius * 0.1);
        (c[0] / d, -c[1] / d, c[2])
    };
    // Fit: scale so the projected extent fills the view at zoom 1000.
    let mut ext = 1e-9f64;
    for q in &polys {
        for v in &q.pts {
            let (x, y, _) = proj(*v);
            ext = ext.max(x.abs()).max(y.abs() * 1000.0 / 640.0);
        }
    }
    let scale = 470.0 / ext * f64::from(cam.zoom_permille.clamp(100, 20_000)) / 1000.0;
    let sx = |x: f64| 500.0 + x * scale;
    let sy = |y: f64| 320.0 + y * scale;

    polys.sort_by(|a, b| {
        let depth =
            |q: &Poly| q.pts.iter().map(|v| to_cam(*v)[2]).sum::<f64>() / q.pts.len() as f64;
        depth(a)
            .partial_cmp(&depth(b))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut out = String::from(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 1000 640\" class=\"led-3d\" role=\"img\">\n<rect width=\"1000\" height=\"640\" fill=\"#0b0b0b\"/>\n",
    );
    for q in &polys {
        let pts: Vec<String> = q
            .pts
            .iter()
            .map(|v| {
                let (x, y, _) = proj(*v);
                format!("{:.1},{:.1}", sx(x), sy(y))
            })
            .collect();
        let _ = writeln!(
            out,
            "<polygon points=\"{}\" fill=\"{}\" fill-opacity=\"{}\" stroke=\"#000\" stroke-opacity=\"0.5\" stroke-width=\"0.4\"/>",
            pts.join(" "),
            q.fill,
            q.opacity
        );
    }
    for (hex, pts) in &paths {
        let line: Vec<String> = pts
            .iter()
            .map(|v| {
                let (x, y, _) = proj(*v);
                format!("{:.1},{:.1}", sx(x), sy(y))
            })
            .collect();
        let _ = writeln!(
            out,
            "<polyline points=\"{}\" fill=\"none\" stroke=\"#{hex}\" stroke-width=\"1.6\" stroke-linejoin=\"round\"/>",
            line.join(" ")
        );
    }
    let _ = writeln!(
        out,
        "<text x=\"12\" y=\"628\" fill=\"#888\" font-family=\"monospace\" font-size=\"12\">{}</text>",
        esc(&format!(
            "az {:.0}\u{b0}  el {:.0}\u{b0}  {}",
            f64::from(cam.azimuth_mdeg) / 1000.0,
            f64::from(cam.elevation_mdeg) / 1000.0,
            p.name
        ))
    );
    out.push_str("</svg>\n");
    out
}
