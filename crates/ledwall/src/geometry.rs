//! Wall geometry: where every panel sits in the set. Walls face +Z (the audience), Y is up.
//! A column hinge > 0 is concave (the wall wraps toward the audience), < 0 convex; a row hinge > 0 tilts the
//! upper rows toward the audience. Port of ledwalltool `Geometry` (MIT, Copyright (c) 2026 Sam Anderson).
//!
//! Frames are rigid transforms in f64 metres. Trigonometry is the one place the core uses floating
//! point; every value that leaves this module is rounded to whole micrometres (`to_um`) so cable
//! lengths and totals stay integer and repeatable. Angles are stored in thousandths of a degree.

use crate::{Edge, LedProject, Wall};

/// A rigid transform: rotation `r` (row-major) then translation `t`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub r: [[f64; 3]; 3],
    pub t: [f64; 3],
}

pub type Vec3 = [f64; 3];

fn rad(mdeg: f64) -> f64 {
    mdeg / 1000.0 * std::f64::consts::PI / 180.0
}

impl Frame {
    pub const IDENTITY: Frame = Frame {
        r: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        t: [0.0; 3],
    };

    pub fn translate(x: f64, y: f64, z: f64) -> Frame {
        Frame {
            t: [x, y, z],
            ..Frame::IDENTITY
        }
    }
    pub fn rot_x(mdeg: f64) -> Frame {
        let (s, c) = rad(mdeg).sin_cos();
        Frame {
            r: [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]],
            t: [0.0; 3],
        }
    }
    pub fn rot_y(mdeg: f64) -> Frame {
        let (s, c) = rad(mdeg).sin_cos();
        Frame {
            r: [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]],
            t: [0.0; 3],
        }
    }
    pub fn rot_z(mdeg: f64) -> Frame {
        let (s, c) = rad(mdeg).sin_cos();
        Frame {
            r: [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]],
            t: [0.0; 3],
        }
    }
    /// `self * other`: apply `other` first, then `self`.
    pub fn mul(&self, o: &Frame) -> Frame {
        let mut r = [[0.0; 3]; 3];
        for (i, row) in r.iter_mut().enumerate() {
            for (j, v) in row.iter_mut().enumerate() {
                *v = (0..3).map(|k| self.r[i][k] * o.r[k][j]).sum();
            }
        }
        let rt = self.apply(o.t);
        Frame { r, t: rt }
    }
    pub fn apply(&self, p: Vec3) -> Vec3 {
        let mut out = [0.0; 3];
        for (i, v) in out.iter_mut().enumerate() {
            *v = (0..3).map(|k| self.r[i][k] * p[k]).sum::<f64>() + self.t[i];
        }
        out
    }
    pub fn inverse(&self) -> Frame {
        let mut r = [[0.0; 3]; 3];
        for (i, row) in r.iter_mut().enumerate() {
            for (j, v) in row.iter_mut().enumerate() {
                *v = self.r[j][i];
            }
        }
        let inv = Frame { r, t: [0.0; 3] };
        let t = inv.apply([-self.t[0], -self.t[1], -self.t[2]]);
        Frame { r, t }
    }
    pub fn origin(&self) -> Vec3 {
        self.t
    }
}

/// Rounds metres to whole micrometres.
pub fn to_um(p: Vec3) -> [i64; 3] {
    [
        (p[0] * 1e6).round() as i64,
        (p[1] * 1e6).round() as i64,
        (p[2] * 1e6).round() as i64,
    ]
}

pub fn from_um(p: [i64; 3]) -> Vec3 {
    [p[0] as f64 / 1e6, p[1] as f64 / 1e6, p[2] as f64 / 1e6]
}

/// Panel size in metres (width, height, depth).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelSize {
    pub w: f64,
    pub h: f64,
    pub d: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WallGeometry {
    pub size: PanelSize,
    /// Frames at the bottom-left of each column; cols+1 entries (last = right edge).
    pub col_frames: Vec<Frame>,
    /// Row walk in the column's local frame; rows+1 entries (last = top edge).
    pub row_frames: Vec<Frame>,
}

impl WallGeometry {
    /// Frame at the panel's bottom-left front corner; the panel spans local [0,w] x [0,h], depth -Z.
    pub fn panel(&self, c: u32, r: u32) -> Frame {
        self.col_frames[c as usize].mul(&self.row_frames[r as usize])
    }
    pub fn center(&self, c: u32, r: u32) -> Vec3 {
        self.panel(c, r)
            .apply([self.size.w / 2.0, self.size.h / 2.0, 0.0])
    }
    /// The point a cable lands on: the middle of the panel's rear face.
    pub fn rear_point(&self, c: u32, r: u32) -> Vec3 {
        self.panel(c, r)
            .apply([self.size.w / 2.0, self.size.h / 2.0, -self.size.d])
    }
}

fn col_walk(wall: &Wall, w: f64) -> Vec<Frame> {
    let mut f = vec![Frame::IDENTITY];
    for c in 0..wall.cols as usize {
        let a = if c + 1 < wall.cols as usize {
            f64::from(wall.col_angles.get(c).copied().unwrap_or(0))
        } else {
            0.0
        };
        let next = f[c]
            .mul(&Frame::translate(w, 0.0, 0.0))
            .mul(&Frame::rot_y(-a));
        f.push(next);
    }
    f
}

fn row_walk(wall: &Wall, h: f64) -> Vec<Frame> {
    let mut f = vec![Frame::IDENTITY];
    for r in 0..wall.rows as usize {
        let a = if r + 1 < wall.rows as usize {
            f64::from(wall.row_angles.get(r).copied().unwrap_or(0))
        } else {
            0.0
        };
        let next = f[r]
            .mul(&Frame::translate(0.0, h, 0.0))
            .mul(&Frame::rot_x(a));
        f.push(next);
    }
    f
}

fn base(w: &Wall) -> Frame {
    let p = from_um(w.position);
    Frame::translate(p[0], p[1], p[2])
        .mul(&Frame::rot_y(f64::from(w.yaw_mdeg)))
        .mul(&Frame::rot_x(f64::from(w.pitch_mdeg)))
        .mul(&Frame::rot_z(f64::from(w.roll_mdeg)))
}

fn build(
    project: &LedProject,
    wi: usize,
    out: &mut Vec<Option<WallGeometry>>,
    visiting: &mut Vec<usize>,
) -> Option<WallGeometry> {
    if let Some(g) = &out[wi] {
        return Some(g.clone());
    }
    let wall = &project.walls[wi];
    let spec = project.panel_types.get(wall.panel_type)?;
    let size = PanelSize {
        w: spec.width.um() as f64 / 1e6,
        h: spec.height.um() as f64 / 1e6,
        d: (if spec.depth.um() > 0 {
            spec.depth.um()
        } else {
            80_000
        }) as f64
            / 1e6,
    };
    let cw = col_walk(wall, size.w);
    let rw = row_walk(wall, size.h);
    visiting.push(wi);
    let parent = wall
        .attach
        .filter(|a| a.parent < project.walls.len() && !visiting.contains(&a.parent))
        .and_then(|a| build(project, a.parent, out, visiting).map(|pg| (a, pg)));
    visiting.pop();
    let cols: Vec<Frame> = if let Some((a, pg)) = parent {
        let pw = &project.walls[a.parent];
        let ang = f64::from(a.angle_mdeg);
        match a.edge {
            Edge::Top => {
                let top = pg.row_frames[pw.rows as usize];
                let mut cols: Vec<Frame> = Vec::new();
                for c in 0..=wall.cols as i64 {
                    let pc = c + i64::from(a.offset_cols);
                    if pc >= 0 && pc <= i64::from(pw.cols) {
                        cols.push(pg.col_frames[pc as usize].mul(&top).mul(&Frame::rot_x(ang)));
                    } else if c > 0 {
                        let prev = cols[c as usize - 1];
                        let ang_prev =
                            f64::from(wall.col_angles.get(c as usize - 1).copied().unwrap_or(0));
                        cols.push(
                            prev.mul(&Frame::translate(size.w, 0.0, 0.0))
                                .mul(&Frame::rot_y(-ang_prev)),
                        );
                    } else {
                        cols.push(pg.col_frames[0].mul(&top).mul(&Frame::rot_x(ang)).mul(
                            &Frame::translate(f64::from(a.offset_cols) * size.w, 0.0, 0.0),
                        ));
                    }
                }
                cols
            }
            Edge::Left => {
                let target = pg.col_frames[0]
                    .mul(&Frame::translate(0.0, a.offset.um() as f64 / 1e6, 0.0))
                    .mul(&Frame::rot_y(ang));
                let b = target.mul(&cw[wall.cols as usize].inverse());
                cw.iter().map(|f| b.mul(f)).collect()
            }
            Edge::Right => {
                let b = pg.col_frames[pw.cols as usize]
                    .mul(&Frame::translate(0.0, a.offset.um() as f64 / 1e6, 0.0))
                    .mul(&Frame::rot_y(-ang));
                cw.iter().map(|f| b.mul(f)).collect()
            }
        }
    } else {
        let b = base(wall);
        cw.iter().map(|f| b.mul(f)).collect()
    };
    let g = WallGeometry {
        size,
        col_frames: cols,
        row_frames: rw,
    };
    out[wi] = Some(g.clone());
    Some(g)
}

/// Geometry of every wall, by wall index (`None` when the panel type is missing).
pub fn compute(project: &LedProject) -> Vec<Option<WallGeometry>> {
    let mut out = vec![None; project.walls.len()];
    let mut visiting = Vec::new();
    for i in 0..project.walls.len() {
        build(project, i, &mut out, &mut visiting);
    }
    out
}

/// Top-down polyline of the wall's bottom edge in its own frame (x, z), metres.
pub fn plan(wall: &Wall, panel_width_um: i64) -> Vec<[f64; 2]> {
    col_walk(wall, panel_width_um as f64 / 1e6)
        .iter()
        .map(|f| [f.t[0], f.t[2]])
        .collect()
}

/// Side polyline of the wall's left edge in its own frame (z, y), metres.
pub fn section(wall: &Wall, panel_height_um: i64) -> Vec<[f64; 2]> {
    row_walk(wall, panel_height_um as f64 / 1e6)
        .iter()
        .map(|f| [f.t[2], f.t[1]])
        .collect()
}

/// Hinge angle (degrees) that makes panels of `width_m` follow a circle of radius `r_m`.
pub fn angle_for_radius(r_m: f64, width_m: f64) -> f64 {
    2.0 * (width_m / (2.0 * r_m)).min(1.0).asin() * 180.0 / std::f64::consts::PI
}

/// Radius (metres) of the circle panels of `width_m` follow at a hinge of `angle_deg`; infinity at 0.
pub fn radius_for_angle(angle_deg: f64, width_m: f64) -> f64 {
    if angle_deg == 0.0 {
        f64::INFINITY
    } else {
        width_m / (2.0 * (angle_deg.abs() * std::f64::consts::PI / 360.0).sin())
    }
}
