//! Builds a [`DrawingView`] straight from a DWG or DXF (no DXF round trip).
//!
//! Model space only. Blocks are expanded with their transform (nested to a
//! fixed depth, with a point budget), curves become short chords. What cannot
//! be drawn as lines (meshes, ACIS solids, surfaces, hatch fills, OLE) is
//! counted in `skipped`, never silently dropped.

use crate::{DrawingView, Group, Run, ViewLayer, ViewText};

/// A text before layout: layer index, colour, x, y, height, rotation, string.
type RawText = (usize, [u8; 3], f64, f64, f64, f64, String);
use acadrust::entities::EntityType;
use acadrust::types::{Color, Vector3};
use std::collections::{BTreeMap, HashMap};
use std::io::Cursor;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ViewError {
    Unreadable(String),
}

impl std::fmt::Display for ViewError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let ViewError::Unreadable(m) = self;
        write!(f, "{m}")
    }
}

const MAX_DEPTH: usize = 12;
const MAX_POINTS: usize = 40_000_000;
const MAX_TEXTS: usize = 150_000;
/// 3D mesh edges go to one extra layer (off at first); past this many points the
/// rest of the meshes are counted in `skipped` instead of drawn.
const MAX_MESH_POINTS: usize = 1_000_000;
const MESH_LAYER: &str = "3D \u{b7} mailles";
const MAX_ARRAY: usize = 20_000;
const ARC_STEP: f64 = std::f64::consts::PI / 24.0;

/// 2D affine map: x' = a x + c y + tx, y' = b x + d y + ty.
#[derive(Clone, Copy)]
struct Xf {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    tx: f64,
    ty: f64,
}

impl Xf {
    const ID: Xf = Xf {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        tx: 0.0,
        ty: 0.0,
    };
    fn apply(&self, x: f64, y: f64) -> (f64, f64) {
        (
            self.a * x + self.c * y + self.tx,
            self.b * x + self.d * y + self.ty,
        )
    }
    /// `self` after `inner` (apply inner first).
    fn after(&self, inner: &Xf) -> Xf {
        Xf {
            a: self.a * inner.a + self.c * inner.b,
            b: self.b * inner.a + self.d * inner.b,
            c: self.a * inner.c + self.c * inner.d,
            d: self.b * inner.c + self.d * inner.d,
            tx: self.a * inner.tx + self.c * inner.ty + self.tx,
            ty: self.b * inner.tx + self.d * inner.ty + self.ty,
        }
    }
    fn scale_y(&self) -> f64 {
        (self.c * self.c + self.d * self.d).sqrt()
    }
    fn angle(&self) -> f64 {
        self.b.atan2(self.a)
    }
}

#[derive(Clone, Copy)]
struct Ctx {
    layer: usize,
    rgb: [u8; 3],
}

#[derive(Default)]
struct GroupAcc {
    runs: Vec<(u32, u32, [f64; 4])>,
    coords: Vec<f64>,
}

struct B<'a> {
    doc: &'a acadrust::CadDocument,
    layer_names: Vec<String>,
    layer_rgb: Vec<[u8; 3]>,
    layer_off: Vec<bool>,
    layer_strokes: Vec<u32>,
    layer_idx: HashMap<String, usize>,
    groups: BTreeMap<(usize, [u8; 3]), GroupAcc>,
    texts: Vec<RawText>,
    skipped: BTreeMap<String, u32>,
    points: usize,
    truncated: bool,
    mesh_points: usize,
}

fn white() -> [u8; 3] {
    [255, 255, 255]
}

fn colour_rgb(c: &Color) -> Option<[u8; 3]> {
    c.rgb().map(|(r, g, b)| [r, g, b])
}

impl<'a> B<'a> {
    fn layer(&mut self, name: &str) -> usize {
        let key = name.to_ascii_lowercase();
        if let Some(&i) = self.layer_idx.get(&key) {
            return i;
        }
        let i = self.layer_names.len();
        self.layer_names.push(name.to_string());
        self.layer_rgb.push(white());
        self.layer_off.push(false);
        self.layer_strokes.push(0);
        self.layer_idx.insert(key, i);
        i
    }

    /// Layer and colour of an entity given what its block insert passes down.
    fn ctx_of(&mut self, common: &acadrust::entities::EntityCommon, parent: Option<Ctx>) -> Ctx {
        let layer = if common.layer == "0" {
            parent.map(|p| p.layer).unwrap_or_else(|| self.layer("0"))
        } else {
            self.layer(&common.layer)
        };
        let rgb = match &common.color {
            Color::ByLayer | Color::None => self.layer_rgb[layer],
            Color::ByBlock => parent.map(|p| p.rgb).unwrap_or(self.layer_rgb[layer]),
            other => colour_rgb(other).unwrap_or(self.layer_rgb[layer]),
        };
        Ctx { layer, rgb }
    }

    /// The extra layer that holds 3D mesh edges (created off, grey), or `None`
    /// once the mesh budget is spent.
    fn mesh_ctx(&mut self, kind: &str) -> Option<Ctx> {
        if self.mesh_points >= MAX_MESH_POINTS {
            *self.skipped.entry(format!("{kind} (limite)")).or_default() += 1;
            return None;
        }
        let layer = self.layer(MESH_LAYER);
        self.layer_rgb[layer] = [150, 150, 165];
        self.layer_off[layer] = true;
        Some(Ctx {
            layer,
            rgb: self.layer_rgb[layer],
        })
    }

    fn mesh_edge(&mut self, ctx: Ctx, xf: &Xf, p: (f64, f64), q: (f64, f64)) {
        if p != q {
            self.mesh_points += 2;
            self.push(ctx, xf, &[p, q]);
        }
    }

    fn push(&mut self, ctx: Ctx, xf: &Xf, pts: &[(f64, f64)]) {
        if pts.len() < 2 || self.points + pts.len() > MAX_POINTS {
            if pts.len() >= 2 {
                self.truncated = true;
            }
            return;
        }
        let acc = self.groups.entry((ctx.layer, ctx.rgb)).or_default();
        let start = (acc.coords.len() / 2) as u32;
        let mut bb = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for &(x, y) in pts {
            let (x, y) = xf.apply(x, y);
            if !x.is_finite() || !y.is_finite() {
                acc.coords.truncate(start as usize * 2);
                return;
            }
            bb[0] = bb[0].min(x);
            bb[1] = bb[1].min(y);
            bb[2] = bb[2].max(x);
            bb[3] = bb[3].max(y);
            acc.coords.push(x);
            acc.coords.push(y);
        }
        acc.runs.push((start, pts.len() as u32, bb));
        self.layer_strokes[ctx.layer] += 1;
        self.points += pts.len();
    }

    fn skip(&mut self, e: &EntityType) {
        let dbg = format!("{e:?}");
        let kind = dbg.split(['(', ' ', '{']).next().unwrap_or("?").to_string();
        *self.skipped.entry(kind).or_default() += 1;
    }

    fn entity(&mut self, e: &EntityType, xf: &Xf, parent: Option<Ctx>, depth: usize) {
        let common = e.common();
        if common.invisible {
            return;
        }
        let ctx = self.ctx_of(common, parent);
        match e {
            EntityType::Line(l) => {
                self.push(ctx, xf, &[(l.start.x, l.start.y), (l.end.x, l.end.y)])
            }
            EntityType::LwPolyline(p) => {
                let v: Vec<(f64, f64, f64)> = p
                    .vertices
                    .iter()
                    .map(|v| (v.location.x, v.location.y, v.bulge))
                    .collect();
                self.polyline(ctx, xf, &v, p.is_closed);
            }
            EntityType::Polyline2D(p) => {
                let v: Vec<(f64, f64, f64)> = p
                    .vertices
                    .iter()
                    .map(|v| (v.location.x, v.location.y, v.bulge))
                    .collect();
                self.polyline(ctx, xf, &v, p.flags.is_closed());
            }
            EntityType::Polyline3D(p) => {
                let v: Vec<(f64, f64, f64)> = p
                    .vertices
                    .iter()
                    .map(|v| (v.position.x, v.position.y, 0.0))
                    .collect();
                self.polyline(ctx, xf, &v, p.flags.closed);
            }
            EntityType::Arc(a) => {
                let flip = a.normal.z < 0.0;
                let (mut s, mut en) = (a.start_angle, a.end_angle);
                if en <= s {
                    en += std::f64::consts::TAU;
                }
                let pts = arc_points(a.center.x, a.center.y, a.radius, s, en, flip);
                s = 0.0;
                let _ = s;
                self.push(ctx, xf, &pts);
            }
            EntityType::Circle(c) => {
                let flip = c.normal.z < 0.0;
                let pts = arc_points(
                    c.center.x,
                    c.center.y,
                    c.radius,
                    0.0,
                    std::f64::consts::TAU,
                    flip,
                );
                self.push(ctx, xf, &pts);
            }
            EntityType::Ellipse(el) => {
                let (mx, my) = (el.major_axis.x, el.major_axis.y);
                let ratio = el.minor_axis_ratio;
                let (mut t0, mut t1) = (el.start_parameter, el.end_parameter);
                if t1 <= t0 {
                    t1 += std::f64::consts::TAU;
                }
                let n = (((t1 - t0) / ARC_STEP).ceil() as usize).clamp(8, 96);
                let pts: Vec<(f64, f64)> = (0..=n)
                    .map(|i| {
                        let t = t0 + (t1 - t0) * i as f64 / n as f64;
                        let (c, s) = (t.cos(), t.sin());
                        (
                            el.center.x + mx * c - my * ratio * s,
                            el.center.y + my * c + mx * ratio * s,
                        )
                    })
                    .collect();
                t0 = 0.0;
                let _ = t0;
                self.push(ctx, xf, &pts);
            }
            EntityType::Spline(s) => {
                let pts = spline_points(
                    &s.control_points,
                    &s.knots,
                    &s.weights,
                    s.degree,
                    &s.fit_points,
                );
                self.push(ctx, xf, &pts);
            }
            EntityType::Solid(s) => {
                let p = [
                    s.first_corner,
                    s.second_corner,
                    s.fourth_corner,
                    s.third_corner,
                ];
                self.quad(ctx, xf, p);
            }
            EntityType::Face3D(f) => {
                let p = [
                    f.first_corner,
                    f.second_corner,
                    f.third_corner,
                    f.fourth_corner,
                ];
                self.quad(ctx, xf, p);
            }
            EntityType::Text(t) => self.text(
                ctx,
                xf,
                t.insertion_point.x,
                t.insertion_point.y,
                t.height,
                t.rotation,
                &t.value,
            ),
            EntityType::MText(t) => {
                let v = clean_mtext(&t.value);
                self.text(
                    ctx,
                    xf,
                    t.insertion_point.x,
                    t.insertion_point.y,
                    t.height,
                    t.rotation,
                    &v,
                )
            }
            EntityType::Insert(ins) => self.insert(ins, xf, ctx, depth),
            EntityType::Dimension(d) => {
                let name = d.base().block_name.clone();
                if !name.is_empty() && depth < MAX_DEPTH {
                    let doc = self.doc;
                    for child in doc.entities_in_block(&name) {
                        self.entity(child, xf, Some(ctx), depth + 1);
                    }
                }
            }
            EntityType::Hatch(h) => self.hatch(ctx, xf, h),
            EntityType::Leader(l) => {
                let pts: Vec<(f64, f64)> = l.vertices.iter().map(|v| (v.x, v.y)).collect();
                self.push(ctx, xf, &pts);
            }
            EntityType::MultiLeader(m) => {
                for root in &m.context.leader_roots {
                    for line in &root.lines {
                        let pts: Vec<(f64, f64)> = line.points.iter().map(|v| (v.x, v.y)).collect();
                        self.push(ctx, xf, &pts);
                    }
                }
            }
            EntityType::PolyfaceMesh(m) => {
                let Some(ctx) = self.mesh_ctx("PolyfaceMesh") else {
                    return;
                };
                // Each edge once (faces share them).
                let mut seen: std::collections::HashSet<(usize, usize)> = Default::default();
                for f in &m.faces {
                    // Negative index: the edge leaving that corner is hidden.
                    let corners: Vec<i16> = [f.index1, f.index2, f.index3, f.index4]
                        .into_iter()
                        .filter(|&i| i != 0)
                        .collect();
                    for (k, &i) in corners.iter().enumerate() {
                        if i < 0 {
                            continue;
                        }
                        let j = corners[(k + 1) % corners.len()];
                        let (a, b) = (i.unsigned_abs() as usize, j.unsigned_abs() as usize);
                        if a == b || !seen.insert((a.min(b), a.max(b))) {
                            continue;
                        }
                        if let (Some(p), Some(q)) = (m.vertices.get(a - 1), m.vertices.get(b - 1)) {
                            self.mesh_edge(
                                ctx,
                                xf,
                                (p.location.x, p.location.y),
                                (q.location.x, q.location.y),
                            );
                        }
                    }
                }
            }
            EntityType::Mesh(m) => {
                let Some(ctx) = self.mesh_ctx("Mesh") else {
                    return;
                };
                let mut seen: std::collections::HashSet<(usize, usize)> = Default::default();
                let mut pairs: Vec<(usize, usize)> = Vec::new();
                if m.edges.is_empty() {
                    for f in &m.faces {
                        let n = f.vertices.len();
                        for k in 0..n {
                            pairs.push((f.vertices[k], f.vertices[(k + 1) % n]));
                        }
                    }
                } else {
                    pairs.extend(m.edges.iter().map(|e| (e.start, e.end)));
                }
                for (a, b) in pairs {
                    if a == b || !seen.insert((a.min(b), a.max(b))) {
                        continue;
                    }
                    if let (Some(p), Some(q)) = (m.vertices.get(a), m.vertices.get(b)) {
                        self.mesh_edge(ctx, xf, (p.x, p.y), (q.x, q.y));
                    }
                }
            }
            EntityType::Block(_) | EntityType::BlockEnd(_) | EntityType::AttributeDefinition(_) => {
            }
            other => self.skip(other),
        }
    }

    /// Hatch boundaries as outlines (the fill and pattern are not painted).
    fn hatch(&mut self, ctx: Ctx, xf: &Xf, h: &acadrust::entities::Hatch) {
        use acadrust::entities::BoundaryEdge;
        let tau = std::f64::consts::TAU;
        for path in &h.paths {
            let mut chain: Vec<(f64, f64)> = Vec::new();
            for edge in &path.edges {
                match edge {
                    BoundaryEdge::Line(l) => {
                        chain.push((l.start.x, l.start.y));
                        chain.push((l.end.x, l.end.y));
                    }
                    BoundaryEdge::CircularArc(a) => {
                        // A clockwise edge is stored mirrored (see the reader's note).
                        let (mut s, mut e) = if a.counter_clockwise {
                            (a.start_angle, a.end_angle)
                        } else {
                            (-a.end_angle, -a.start_angle)
                        };
                        while e <= s {
                            e += tau;
                        }
                        if e - s > tau {
                            s = 0.0;
                            e = tau;
                        }
                        chain.extend(arc_points(a.center.x, a.center.y, a.radius, s, e, false));
                    }
                    BoundaryEdge::EllipticArc(el) => {
                        let (mx, my) = (el.major_axis_endpoint.x, el.major_axis_endpoint.y);
                        let (mut t0, mut t1) = if el.counter_clockwise {
                            (el.start_angle, el.end_angle)
                        } else {
                            (-el.end_angle, -el.start_angle)
                        };
                        while t1 <= t0 {
                            t1 += tau;
                        }
                        let n = (((t1 - t0) / ARC_STEP).ceil() as usize).clamp(8, 96);
                        for i in 0..=n {
                            let t = t0 + (t1 - t0) * i as f64 / n as f64;
                            let (c, sn) = (t.cos(), t.sin());
                            chain.push((
                                el.center.x + mx * c - my * el.minor_axis_ratio * sn,
                                el.center.y + my * c + mx * el.minor_axis_ratio * sn,
                            ));
                        }
                        t0 = 0.0;
                        let _ = t0;
                    }
                    BoundaryEdge::Spline(sp) => {
                        let fit: Vec<Vector3> = sp
                            .fit_points
                            .iter()
                            .map(|p| Vector3::new(p.x, p.y, 0.0))
                            .collect();
                        chain.extend(spline_points(
                            &sp.control_points,
                            &sp.knots,
                            &[],
                            sp.degree,
                            &fit,
                        ));
                    }
                    BoundaryEdge::Polyline(pl) => {
                        let v: Vec<(f64, f64, f64)> =
                            pl.vertices.iter().map(|p| (p.x, p.y, p.z)).collect();
                        // Drawn on its own: a polyline edge is a whole loop.
                        if !chain.is_empty() {
                            let done = std::mem::take(&mut chain);
                            self.push(ctx, xf, &done);
                        }
                        self.polyline(ctx, xf, &v, pl.is_closed);
                    }
                }
            }
            if chain.len() > 1 {
                self.push(ctx, xf, &chain);
            }
        }
    }

    fn quad(&mut self, ctx: Ctx, xf: &Xf, p: [Vector3; 4]) {
        let mut pts: Vec<(f64, f64)> = p.iter().map(|v| (v.x, v.y)).collect();
        pts.dedup();
        if pts.len() > 2 {
            pts.push(pts[0]);
        }
        self.push(ctx, xf, &pts);
    }

    fn polyline(&mut self, ctx: Ctx, xf: &Xf, v: &[(f64, f64, f64)], closed: bool) {
        let mut pts: Vec<(f64, f64)> = Vec::with_capacity(v.len());
        let n = v.len();
        for i in 0..n {
            let (x, y, bulge) = v[i];
            pts.push((x, y));
            let last = i + 1 == n;
            if bulge != 0.0 && (!last || closed) {
                let (nx, ny, _) = v[(i + 1) % n];
                bulge_points((x, y), (nx, ny), bulge, &mut pts);
            }
        }
        if closed && n > 1 {
            pts.push(pts[0]);
        }
        self.push(ctx, xf, &pts);
    }

    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, ctx: Ctx, xf: &Xf, x: f64, y: f64, h: f64, rot: f64, s: &str) {
        let s = s.trim();
        if s.is_empty() || self.texts.len() >= MAX_TEXTS || h <= 0.0 {
            return;
        }
        let (px, py) = xf.apply(x, y);
        if !px.is_finite() || !py.is_finite() {
            return;
        }
        let h = h * xf.scale_y();
        self.texts.push((
            ctx.layer,
            ctx.rgb,
            px,
            py,
            h,
            rot + xf.angle(),
            s.chars().take(200).collect(),
        ));
    }

    fn insert(&mut self, ins: &acadrust::entities::Insert, xf: &Xf, ctx: Ctx, depth: usize) {
        if depth >= MAX_DEPTH {
            self.truncated = true;
            return;
        }
        let doc = self.doc;
        let base = doc
            .block_records
            .get(&ins.block_name)
            .and_then(|br| doc.get_entity(br.block_entity_handle))
            .and_then(|e| match e {
                EntityType::Block(b) => Some((b.base_point.x, b.base_point.y)),
                _ => None,
            })
            .unwrap_or((0.0, 0.0));
        let flip = if ins.normal.z < 0.0 { -1.0 } else { 1.0 };
        let (sx, sy) = (ins.x_scale() * flip, ins.y_scale());
        let (cr, sr) = (ins.rotation.cos(), ins.rotation.sin());
        let (cols, rows) = (
            ins.column_count.max(1) as usize,
            ins.row_count.max(1) as usize,
        );
        if cols * rows > MAX_ARRAY {
            self.truncated = true;
            return;
        }
        for r in 0..rows {
            for c in 0..cols {
                let (ox, oy) = (c as f64 * ins.column_spacing, r as f64 * ins.row_spacing);
                let local = Xf {
                    a: cr * sx,
                    b: sr * sx,
                    c: -sr * sy,
                    d: cr * sy,
                    tx: ins.insert_point.x + cr * ox - sr * oy,
                    ty: ins.insert_point.y + sr * ox + cr * oy,
                };
                let shift = Xf {
                    tx: -base.0,
                    ty: -base.1,
                    ..Xf::ID
                };
                let child = xf.after(&local).after(&shift);
                for e in doc.entities_in_block(&ins.block_name) {
                    self.entity(e, &child, Some(ctx), depth + 1);
                    if self.truncated && self.points >= MAX_POINTS {
                        return;
                    }
                }
            }
        }
    }
}

fn arc_points(cx: f64, cy: f64, r: f64, a0: f64, a1: f64, flip: bool) -> Vec<(f64, f64)> {
    let n = (((a1 - a0) / ARC_STEP).ceil() as usize).clamp(4, 96);
    (0..=n)
        .map(|i| {
            let t = a0 + (a1 - a0) * i as f64 / n as f64;
            let x = cx + r * t.cos();
            let y = cy + r * t.sin();
            if flip { (-x, y) } else { (x, y) }
        })
        .collect()
}

/// Intermediate points of a bulged span (the end point is added by the caller).
fn bulge_points(p0: (f64, f64), p1: (f64, f64), bulge: f64, out: &mut Vec<(f64, f64)>) {
    let (dx, dy) = (p1.0 - p0.0, p1.1 - p0.1);
    let chord = (dx * dx + dy * dy).sqrt();
    if chord <= 0.0 || !bulge.is_finite() {
        return;
    }
    let theta = 4.0 * bulge.atan();
    let radius = chord / (2.0 * (theta / 2.0).sin().abs());
    let mid = ((p0.0 + p1.0) / 2.0, (p0.1 + p1.1) / 2.0);
    let h = (radius * radius - chord * chord / 4.0).max(0.0).sqrt();
    let (nx, ny) = (-dy / chord, dx / chord);
    let sign = if bulge > 0.0 { 1.0 } else { -1.0 };
    let big = if theta.abs() > std::f64::consts::PI {
        -1.0
    } else {
        1.0
    };
    let (cx, cy) = (mid.0 - sign * big * nx * h, mid.1 - sign * big * ny * h);
    let a0 = (p0.1 - cy).atan2(p0.0 - cx);
    let n = ((theta.abs() / ARC_STEP).ceil() as usize).clamp(2, 64);
    for i in 1..n {
        let t = a0 + theta * i as f64 / n as f64;
        out.push((cx + radius * t.cos(), cy + radius * t.sin()));
    }
}

fn spline_points(
    ctrl: &[Vector3],
    knots: &[f64],
    weights: &[f64],
    degree: i32,
    fit: &[Vector3],
) -> Vec<(f64, f64)> {
    let p = degree.max(1) as usize;
    let n = ctrl.len();
    if n > p && knots.len() == n + p + 1 {
        let (lo, hi) = (knots[p], knots[n]);
        if hi > lo && lo.is_finite() && hi.is_finite() {
            let samples = (n * 4).clamp(8, 128);
            let rational = weights.len() == n && weights.iter().all(|w| *w > 0.0);
            let mut out = Vec::with_capacity(samples + 1);
            for i in 0..=samples {
                let u = lo + (hi - lo) * i as f64 / samples as f64;
                out.push(de_boor(ctrl, knots, weights, rational, p, u));
            }
            return out;
        }
    }
    let src = if !fit.is_empty() { fit } else { ctrl };
    src.iter().map(|v| (v.x, v.y)).collect()
}

fn de_boor(
    ctrl: &[Vector3],
    knots: &[f64],
    w: &[f64],
    rational: bool,
    p: usize,
    u: f64,
) -> (f64, f64) {
    let n = ctrl.len();
    let mut k = p;
    while k + 1 < n && u >= knots[k + 1] {
        k += 1;
    }
    let mut d: Vec<(f64, f64, f64)> = (0..=p)
        .map(|j| {
            let i = j + k - p;
            let wt = if rational { w[i] } else { 1.0 };
            (ctrl[i].x * wt, ctrl[i].y * wt, wt)
        })
        .collect();
    for r in 1..=p {
        for j in (r..=p).rev() {
            let i = j + k - p;
            let den = knots[i + p + 1 - r] - knots[i];
            let a = if den.abs() < 1e-12 {
                0.0
            } else {
                (u - knots[i]) / den
            };
            d[j] = (
                (1.0 - a) * d[j - 1].0 + a * d[j].0,
                (1.0 - a) * d[j - 1].1 + a * d[j].1,
                (1.0 - a) * d[j - 1].2 + a * d[j].2,
            );
        }
    }
    let (x, y, wt) = d[p];
    if rational && wt.abs() > 1e-12 {
        (x / wt, y / wt)
    } else {
        (x, y)
    }
}

/// Plain text of an MTEXT value: formatting codes dropped, `\P` a space.
fn clean_mtext(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '{' | '}' => {}
            '\\' => match it.next() {
                Some('P') | Some('p') => out.push(' '),
                Some('\\') => out.push('\\'),
                Some('{') => out.push('{'),
                Some('}') => out.push('}'),
                Some(_) => {
                    for d in it.by_ref() {
                        if d == ';' {
                            break;
                        }
                    }
                }
                None => {}
            },
            c => out.push(c),
        }
    }
    out
}

/// Box of the main part of the drawing, for "fit". Stroke centres are counted
/// on a coarse grid; occupied cells that touch (gaps of up to two cells are
/// bridged) form islands, and the box holds the biggest island plus any island
/// with at least 5 % of its strokes. A marker far from the building, or a
/// handful of strays, no longer shrinks the plan to a dot; everything stays
/// reachable by zooming out. Layers that open hidden do not count.
fn core_extents(
    groups: &BTreeMap<(usize, [u8; 3]), GroupAcc>,
    texts: &[RawText],
    all: [f64; 4],
    off: &[bool],
) -> [f64; 4] {
    const N: usize = 96;
    const BRIDGE: i64 = 2;
    let shown = |layer: usize| !off.get(layer).copied().unwrap_or(false);
    // (centre x, centre y, bbox) of every shown stroke and text.
    let mut items: Vec<(f64, f64, [f64; 4])> = Vec::new();
    for (&(layer, _), g) in groups {
        if shown(layer) {
            for r in &g.runs {
                items.push(((r.2[0] + r.2[2]) / 2.0, (r.2[1] + r.2[3]) / 2.0, r.2));
            }
        }
    }
    for t in texts {
        items.push((t.2, t.3, [t.2, t.3, t.2, t.3]));
    }
    if items.len() < 20 {
        return all;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for &(x, y, _) in &items {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    let (cw, ch) = (
        ((x1 - x0) / N as f64).max(1e-9),
        ((y1 - y0) / N as f64).max(1e-9),
    );
    let cell = |x: f64, y: f64| {
        (
            (((x - x0) / cw) as usize).min(N - 1),
            (((y - y0) / ch) as usize).min(N - 1),
        )
    };
    let mut count = vec![0usize; N * N];
    for &(x, y, _) in &items {
        let (cx, cy) = cell(x, y);
        count[cy * N + cx] += 1;
    }
    // Islands: flood fill over occupied cells, bridging small gaps.
    let mut island = vec![usize::MAX; N * N];
    let mut weights: Vec<usize> = Vec::new();
    for start in 0..N * N {
        if count[start] == 0 || island[start] != usize::MAX {
            continue;
        }
        let id = weights.len();
        let mut w = 0;
        let mut stack = vec![start];
        island[start] = id;
        while let Some(c) = stack.pop() {
            w += count[c];
            let (cx, cy) = ((c % N) as i64, (c / N) as i64);
            for dy in -BRIDGE..=BRIDGE {
                for dx in -BRIDGE..=BRIDGE {
                    let (nx, ny) = (cx + dx, cy + dy);
                    if nx < 0 || ny < 0 || nx >= N as i64 || ny >= N as i64 {
                        continue;
                    }
                    let n = ny as usize * N + nx as usize;
                    if count[n] > 0 && island[n] == usize::MAX {
                        island[n] = id;
                        stack.push(n);
                    }
                }
            }
        }
        weights.push(w);
    }
    let top = weights.iter().copied().max().unwrap_or(0);
    let mut core = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for &(x, y, bb) in &items {
        let (cx, cy) = cell(x, y);
        if weights[island[cy * N + cx]] * 20 >= top {
            core[0] = core[0].min(bb[0]);
            core[1] = core[1].min(bb[1]);
            core[2] = core[2].max(bb[2]);
            core[3] = core[3].max(bb[3]);
        }
    }
    if core[0] > core[2] { all } else { core }
}

/// Read a DWG (`AC10xx` header) or a DXF and build its display list.
pub fn build_view(bytes: &[u8]) -> Result<DrawingView, ViewError> {
    let is_dwg = bytes.len() > 6 && bytes.starts_with(b"AC10");
    // The third-party reader may panic on a damaged file: refuse it instead.
    let doc = std::panic::catch_unwind(|| {
        if is_dwg {
            acadrust::DwgReader::from_stream(Cursor::new(bytes.to_vec()))
                .read()
                .map_err(|e| e.to_string())
        } else {
            acadrust::DxfReader::from_reader(Cursor::new(bytes.to_vec()))
                .and_then(|r| r.read())
                .map_err(|e| e.to_string())
        }
    })
    .map_err(|_| ViewError::Unreadable("fichier illisible ou endommagé".into()))?
    .map_err(|e| ViewError::Unreadable(format!("fichier illisible : {e}")))?;

    let mut b = B {
        doc: &doc,
        layer_names: Vec::new(),
        layer_rgb: Vec::new(),
        layer_off: Vec::new(),
        layer_strokes: Vec::new(),
        layer_idx: HashMap::new(),
        groups: BTreeMap::new(),
        texts: Vec::new(),
        skipped: BTreeMap::new(),
        points: 0,
        truncated: false,
        mesh_points: 0,
    };
    for l in doc.layers.iter() {
        let i = b.layer(&l.name);
        b.layer_rgb[i] = colour_rgb(&l.color).unwrap_or_else(white);
        b.layer_off[i] = l.flags.off || l.flags.frozen;
    }
    for e in doc.model_space_entities() {
        b.entity(e, &Xf::ID, None, 0);
    }

    // Extents over every stroke and text, then points relative to the origin.
    let mut ext = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for g in b.groups.values() {
        for r in &g.runs {
            ext[0] = ext[0].min(r.2[0]);
            ext[1] = ext[1].min(r.2[1]);
            ext[2] = ext[2].max(r.2[2]);
            ext[3] = ext[3].max(r.2[3]);
        }
    }
    for t in &b.texts {
        ext[0] = ext[0].min(t.2);
        ext[1] = ext[1].min(t.3);
        ext[2] = ext[2].max(t.2);
        ext[3] = ext[3].max(t.3);
    }
    if ext[0] > ext[2] {
        ext = [0.0; 4];
    }
    let core = core_extents(&b.groups, &b.texts, ext, &b.layer_off);
    let origin = [(ext[0] + ext[2]) / 2.0, (ext[1] + ext[3]) / 2.0];
    let rel = |x: f64, y: f64| ((x - origin[0]) as f32, (y - origin[1]) as f32);

    let groups = b
        .groups
        .into_iter()
        .map(|((layer, rgb), acc)| {
            let mut idx: Vec<usize> = (0..acc.runs.len()).collect();
            let size = |i: usize| {
                let bb = acc.runs[i].2;
                (bb[2] - bb[0]).max(bb[3] - bb[1])
            };
            idx.sort_by(|&x, &y| size(y).total_cmp(&size(x)));
            let mut coords: Vec<f32> = Vec::with_capacity(acc.coords.len());
            let mut runs = Vec::with_capacity(idx.len());
            for i in idx {
                let (start, len, bb) = acc.runs[i];
                let ns = (coords.len() / 2) as u32;
                for k in 0..len as usize {
                    let (x, y) = rel(
                        acc.coords[(start as usize + k) * 2],
                        acc.coords[(start as usize + k) * 2 + 1],
                    );
                    coords.push(x);
                    coords.push(y);
                }
                let (x0, y0) = rel(bb[0], bb[1]);
                let (x1, y1) = rel(bb[2], bb[3]);
                runs.push(Run {
                    start: ns,
                    len,
                    bbox: [x0, y0, x1, y1],
                });
            }
            Group {
                layer: layer as u32,
                rgb,
                runs,
                coords,
            }
        })
        .collect();
    let texts = b
        .texts
        .into_iter()
        .map(|(layer, rgb, x, y, h, rot, text)| {
            let (px, py) = rel(x, y);
            ViewText {
                layer: layer as u32,
                rgb,
                at: [px, py],
                height: h as f32,
                rotation: rot as f32,
                text,
            }
        })
        .collect();
    let layers = (0..b.layer_names.len())
        .map(|i| ViewLayer {
            name: b.layer_names[i].clone(),
            rgb: b.layer_rgb[i],
            off: b.layer_off[i],
            strokes: b.layer_strokes[i],
        })
        .collect();
    Ok(DrawingView {
        origin,
        extents: ext,
        core,
        layers,
        groups,
        texts,
        skipped: b.skipped.into_iter().collect(),
        truncated: b.truncated,
    })
}
