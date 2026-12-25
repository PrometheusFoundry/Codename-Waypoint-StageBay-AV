//! DXF plan adapter (ADR-0001, option D: DXF exported from AutoCAD).
//!
//! Pure: it reads DXF bytes it is given and never touches the file system or
//! the network. Coordinates stay in drawing units (`f64`, as DXF stores them)
//! for display. Cable lengths leave this crate only as integer micrometres,
//! and only when `$INSUNITS` names a unit with an exact micrometre factor;
//! otherwise every traced leg is unresolved. Nothing is guessed.
//!
//! Arcs from polyline bulges are measured exactly as geometry (arc length
//! `c·θ / (2·sin(θ/2))` with `θ = 4·atan(bulge)`), then converted like any
//! straight span. A DXF ARC entity is measured the same way (see
//! [`arc_as_span`]): one span with a bulge, for a +Z extrusion and a real
//! sweep only. Not supported yet (reported, never measured): circles,
//! ellipses, splines, block/OCS transforms, paper space, xrefs, DWG.

use cablepath_domain::{
    DrawingScale, LinearUnit, Route, RouteSegment, ScaleError, ScaleOrigin, SegmentStatus,
    SourceRef,
};
pub mod dwg;

use dxf::Drawing;
use dxf::entities::EntityType;
use dxf::enums::{AcadVersion, Units};

pub const PARSER: &str = "dxf 0.6.2";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pt {
    pub x: f64,
    pub y: f64,
}

/// A measurable polyline or line in model space, in drawing units.
#[derive(Clone, Debug, PartialEq)]
pub struct PlanPath {
    pub handle: String,
    pub layer: String,
    pub points: Vec<Pt>,
    /// `bulges[i]` belongs to the span from `points[i]` to `points[i + 1]`.
    pub bulges: Vec<f64>,
    /// Elevation of each point in drawing units, for 3D polylines and LINEs;
    /// empty means a flat path (every elevation 0). Lengths include the rise
    /// of each span: `√(plan length² + Δz²)`.
    pub z: Vec<f64>,
    pub closed: bool,
}

/// A block reference (equipment), with its attributes.
#[derive(Clone, Debug, PartialEq)]
pub struct PlanBlock {
    pub handle: String,
    pub layer: String,
    pub block: String,
    pub tag: Option<String>,
    pub attributes: Vec<(String, String)>,
    pub at: Pt,
}

impl PlanBlock {
    pub fn snap_id(&self) -> String {
        format!("b:{}", self.handle)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlanText {
    pub layer: String,
    pub text: String,
    pub at: Pt,
    pub height: f64,
}

/// An entity that is drawn but cannot be traced or measured, by handle.
#[derive(Clone, Debug, PartialEq)]
pub struct Unsupported {
    pub handle: String,
    pub layer: String,
    pub kind: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub file_name: String,
    pub dxf_version: String,
    /// Raw `$INSUNITS`; `None` before R2000 (the header has no such value).
    pub insunits_raw: Option<i32>,
    /// Exact micrometres per drawing unit declared by the file header.
    pub um_per_unit: Option<i64>,
    /// How drawing units become lengths. Starts from the header (or
    /// `Unknown`); the project replaces it with a unit the user confirmed
    /// or a calibration (ADR-0004). Tracing measures with this only.
    pub scale: DrawingScale,
    pub layers: Vec<String>,
    pub paths: Vec<PlanPath>,
    pub equipment: Vec<PlanBlock>,
    pub texts: Vec<PlanText>,
    pub unsupported: Vec<Unsupported>,
    /// (min, max) over paths, equipment and texts; zero box when empty.
    pub extents: (Pt, Pt),
}

/// A point the user can click while tracing: a path vertex or a block.
#[derive(Clone, Debug, PartialEq)]
pub struct SnapPoint {
    /// `v:<handle>:<index>` or `b:<handle>`.
    pub id: String,
    pub at: Pt,
    pub layer: String,
    /// Equipment tag, for block snap points.
    pub tag: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CadError {
    Parse(String),
    TooFewPoints,
    UnknownSnapPoint(String),
    Write(String),
}

impl std::fmt::Display for CadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CadError::Parse(m) => write!(f, "DXF illisible (détail : {m})"),
            CadError::TooFewPoints => write!(f, "un parcours demande au moins deux points"),
            CadError::UnknownSnapPoint(id) => write!(f, "point d'accroche inconnu : {id}"),
            CadError::Write(m) => write!(f, "écriture DXF impossible (détail : {m})"),
        }
    }
}

impl std::error::Error for CadError {}

/// Exact micrometres per unit. Units without an exact integer factor (US
/// survey feet, astronomical units, ...) stay unknown.
fn um_per_unit(u: Units) -> Option<i64> {
    Some(match u {
        Units::Millimeters => 1_000,
        Units::Centimeters => 10_000,
        Units::Decimeters => 100_000,
        Units::Meters => 1_000_000,
        Units::Inches => 25_400,
        Units::Feet => 304_800,
        Units::Yards => 914_400,
        _ => return None,
    })
}

/// The scale the file header declares, or `Unknown`.
pub fn header_scale(um_per_unit: Option<i64>) -> DrawingScale {
    match um_per_unit.and_then(LinearUnit::from_um_per_unit) {
        Some(unit) => DrawingScale::Units {
            unit,
            origin: ScaleOrigin::FileHeader,
        },
        None => DrawingScale::Unknown,
    }
}

fn has_insunits(v: AcadVersion) -> bool {
    !matches!(
        v,
        AcadVersion::Version_1_0
            | AcadVersion::Version_1_2
            | AcadVersion::Version_1_40
            | AcadVersion::Version_2_05
            | AcadVersion::Version_2_10
            | AcadVersion::Version_2_21
            | AcadVersion::Version_2_22
            | AcadVersion::Version_2_5
            | AcadVersion::Version_2_6
            | AcadVersion::R9
            | AcadVersion::R10
            | AcadVersion::R11
            | AcadVersion::R12
            | AcadVersion::R13
            | AcadVersion::R14
    )
}

fn finite(p: Pt) -> bool {
    p.x.is_finite() && p.y.is_finite()
}

/// Read a drawing: a DXF as is, a DWG converted to DXF first (see [`dwg`]).
pub fn parse_drawing(bytes: &[u8], file_name: &str) -> Result<Plan, CadError> {
    if dwg::is_dwg(bytes) {
        let (dxf, _) = dwg::dwg_to_dxf(bytes)?;
        return parse_dxf(&dxf, file_name);
    }
    parse_dxf(bytes, file_name)
}

/// DXF bytes of a drawing: the bytes themselves for a DXF, the converted
/// drawing for a DWG.
pub fn drawing_as_dxf(bytes: &[u8]) -> Result<Vec<u8>, CadError> {
    if dwg::is_dwg(bytes) {
        return Ok(dwg::dwg_to_dxf(bytes)?.0);
    }
    Ok(bytes.to_vec())
}

/// Read a DXF (ASCII) from bytes. Model-space LINE, LWPOLYLINE and simple
/// POLYLINE become paths; INSERTs become equipment; TEXT is kept for display.
pub fn parse_dxf(bytes: &[u8], file_name: &str) -> Result<Plan, CadError> {
    // The third-party reader may panic on a damaged file: refuse it instead.
    let drawing = std::panic::catch_unwind(|| Drawing::load(&mut &bytes[..]))
        .map_err(|_| CadError::Parse("fichier DXF illisible ou endommagé".into()))?
        .map_err(|e| CadError::Parse(e.to_string()))?;
    let version = drawing.header.version;
    let (insunits_raw, um) = if has_insunits(version) {
        let u = drawing.header.default_drawing_units;
        (Some(u as i32), um_per_unit(u))
    } else {
        (None, None)
    };
    let mut layers: Vec<String> = drawing.layers().map(|l| l.name.clone()).collect();
    layers.sort();

    let mut paths = Vec::new();
    let mut equipment = Vec::new();
    let mut texts = Vec::new();
    let mut unsupported = Vec::new();
    for e in drawing.entities() {
        let handle = format!("{:X}", e.common.handle.0);
        let layer = e.common.layer.clone();
        let skip = |kind: &str, unsupported: &mut Vec<Unsupported>| {
            unsupported.push(Unsupported {
                handle: handle.clone(),
                layer: layer.clone(),
                kind: kind.to_string(),
            })
        };
        if e.common.is_in_paper_space {
            skip("paper space", &mut unsupported);
            continue;
        }
        let path = |points: Vec<Pt>, bulges: Vec<f64>, closed: bool| PlanPath {
            handle: handle.clone(),
            layer: layer.clone(),
            points,
            bulges,
            z: Vec::new(),
            closed,
        };
        match &e.specific {
            EntityType::Line(l) => paths.push(PlanPath {
                z: vec![l.p1.z, l.p2.z],
                ..path(
                    vec![
                        Pt {
                            x: l.p1.x,
                            y: l.p1.y,
                        },
                        Pt {
                            x: l.p2.x,
                            y: l.p2.y,
                        },
                    ],
                    vec![0.0],
                    false,
                )
            }),
            EntityType::LwPolyline(p) => paths.push(path(
                p.vertices.iter().map(|v| Pt { x: v.x, y: v.y }).collect(),
                p.vertices.iter().map(|v| v.bulge).collect(),
                p.is_closed(),
            )),
            EntityType::Polyline(p)
                if !(p.is_3d_polygon_mesh()
                    || p.is_polyface_mesh()
                    || p.curve_fit_vertices_added()
                    || p.spline_fit_vertices_added()) =>
            {
                let vs: Vec<_> = p.vertices().collect();
                // Only a 3D polyline carries a real elevation per vertex; a
                // 2D polyline's vertex Z is one constant elevation.
                let z = if p.is_3d_polyline() {
                    vs.iter().map(|v| v.location.z).collect()
                } else {
                    Vec::new()
                };
                paths.push(PlanPath {
                    z,
                    ..path(
                        vs.iter()
                            .map(|v| Pt {
                                x: v.location.x,
                                y: v.location.y,
                            })
                            .collect(),
                        vs.iter().map(|v| v.bulge).collect(),
                        p.is_closed(),
                    )
                })
            }
            EntityType::Arc(a) => match arc_as_span(
                (a.center.x, a.center.y),
                a.radius,
                a.start_angle,
                a.end_angle,
                (a.normal.x, a.normal.y, a.normal.z),
            ) {
                Some((start, end, bulge)) => paths.push(path(vec![start, end], vec![bulge], false)),
                None => skip("Arc (not measurable)", &mut unsupported),
            },
            EntityType::Insert(ins) => {
                let attributes: Vec<(String, String)> = ins
                    .attributes()
                    .map(|a| (a.attribute_tag.clone(), a.value.clone()))
                    .collect();
                let tag = attributes
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case("TAG"))
                    .map(|(_, v)| v.clone());
                equipment.push(PlanBlock {
                    handle: handle.clone(),
                    layer: layer.clone(),
                    block: ins.name.clone(),
                    tag,
                    attributes,
                    at: Pt {
                        x: ins.location.x,
                        y: ins.location.y,
                    },
                })
            }
            EntityType::Text(t) => texts.push(PlanText {
                layer: layer.clone(),
                text: t.value.clone(),
                at: Pt {
                    x: t.location.x,
                    y: t.location.y,
                },
                height: t.text_height,
            }),
            other => {
                let kind = format!("{other:?}");
                let kind = kind
                    .split(['(', ' ', '{'])
                    .next()
                    .unwrap_or("?")
                    .to_string();
                skip(&kind, &mut unsupported);
            }
        }
    }
    // Non-finite geometry never becomes a path.
    paths.retain(|p| {
        let ok = p.points.iter().all(|&q| finite(q))
            && p.bulges.iter().all(|b| b.is_finite())
            && p.z.iter().all(|z| z.is_finite());
        if !ok {
            unsupported.push(Unsupported {
                handle: p.handle.clone(),
                layer: p.layer.clone(),
                kind: "non-finite geometry".into(),
            });
        }
        ok && p.points.len() >= 2
    });
    equipment.retain(|b| finite(b.at));
    texts.retain(|t| finite(t.at));

    let all = paths
        .iter()
        .flat_map(|p| p.points.iter().copied())
        .chain(equipment.iter().map(|b| b.at))
        .chain(texts.iter().map(|t| t.at));
    let mut ext: Option<(Pt, Pt)> = None;
    for q in all {
        ext = Some(match ext {
            None => (q, q),
            Some((lo, hi)) => (
                Pt {
                    x: lo.x.min(q.x),
                    y: lo.y.min(q.y),
                },
                Pt {
                    x: hi.x.max(q.x),
                    y: hi.y.max(q.y),
                },
            ),
        });
    }
    let zero = Pt { x: 0.0, y: 0.0 };
    Ok(Plan {
        file_name: file_name.to_string(),
        dxf_version: format!("{version:?}"),
        insunits_raw,
        um_per_unit: um,
        scale: header_scale(um),
        layers,
        paths,
        equipment,
        texts,
        unsupported,
        extents: ext.unwrap_or((zero, zero)),
    })
}

impl Plan {
    /// Every clickable point: equipment first, then path vertices. (The plan
    /// view draws equipment on top so a click on equipment picks it.)
    pub fn snap_points(&self) -> Vec<SnapPoint> {
        let blocks = self.equipment.iter().map(|b| SnapPoint {
            id: b.snap_id(),
            at: b.at,
            layer: b.layer.clone(),
            tag: b.tag.clone(),
        });
        let vertices = self.paths.iter().flat_map(|p| {
            p.points.iter().enumerate().map(move |(i, &at)| SnapPoint {
                id: format!("v:{}:{i}", p.handle),
                at,
                layer: p.layer.clone(),
                tag: None,
            })
        });
        blocks.chain(vertices).collect()
    }

    /// The snap point with this id: the same answer as searching
    /// `snap_points()`, without building (and formatting) every id.
    pub fn find_snap_point(&self, id: &str) -> Option<SnapPoint> {
        if let Some(b) = self.equipment.iter().find(|b| b.snap_id() == id) {
            return Some(SnapPoint {
                id: id.to_string(),
                at: b.at,
                layer: b.layer.clone(),
                tag: b.tag.clone(),
            });
        }
        let (handle, idx) = id.strip_prefix("v:")?.rsplit_once(':')?;
        let i: usize = idx.parse().ok()?;
        if i.to_string() != idx {
            return None;
        }
        self.paths
            .iter()
            .filter(|p| p.handle == handle)
            .find_map(|p| {
                p.points.get(i).map(|&at| SnapPoint {
                    id: id.to_string(),
                    at,
                    layer: p.layer.clone(),
                    tag: None,
                })
            })
    }
}

/// A cable path traced on the plan, ready for the calculation engine.
#[derive(Clone, Debug, PartialEq)]
pub struct TracedRoute {
    pub route: Route,
    /// `FROM → TO` from equipment tags when both ends are equipment.
    pub label: String,
    /// TAG of the first and last picked point (equipment), when it has one.
    pub from_tag: Option<String>,
    pub to_tag: Option<String>,
    /// Where to draw it: the picks, with the path vertices walked in between.
    pub polyline: Vec<Pt>,
}

fn dist(a: Pt, b: Pt) -> f64 {
    (b.x - a.x).hypot(b.y - a.y)
}

/// Length of a polyline span from `a` to `b` with DXF `bulge` (tan of a
/// quarter of the included angle; 0 is a straight span). Pure geometry in
/// drawing units: `θ = 4·atan(|bulge|)`, arc = `c·θ / (2·sin(θ/2))`.
pub fn span_length(a: Pt, b: Pt, bulge: f64) -> f64 {
    let c = dist(a, b);
    if bulge == 0.0 || c == 0.0 {
        return c;
    }
    let theta = 4.0 * bulge.abs().atan();
    c * theta / (2.0 * (theta / 2.0).sin())
}

/// A DXF ARC as one polyline span: start point, end point and the bulge
/// (`tan(sweep / 4)`, positive counter-clockwise, as ARCs always run). Pure
/// geometry in drawing units; the length then comes from [`span_length`].
///
/// `None` (so the arc is reported as unsupported, never measured) when the
/// radius or angles are not finite, the radius is not positive, the sweep is
/// empty or a full turn (a circle is not an ARC), or the extrusion normal is
/// not +Z (a mirrored or tilted plane needs an OCS transform, not supported).
pub fn arc_as_span(
    center: (f64, f64),
    radius: f64,
    start_deg: f64,
    end_deg: f64,
    normal: (f64, f64, f64),
) -> Option<(Pt, Pt, f64)> {
    let finite_all = [center.0, center.1, radius, start_deg, end_deg]
        .iter()
        .all(|v| v.is_finite());
    if !finite_all || radius <= 0.0 {
        return None;
    }
    // Default normal is exactly +Z; allow only float noise around it.
    if normal.0.abs() > 1e-9 || normal.1.abs() > 1e-9 || normal.2 < 1.0 - 1e-9 {
        return None;
    }
    let sweep = (end_deg - start_deg).rem_euclid(360.0);
    if !(1e-9..=360.0 - 1e-9).contains(&sweep) {
        return None;
    }
    // Endpoints are rounded to 1e-9 drawing units so that trigonometry noise
    // (1e-13 on a 1000-unit radius) does not stop an arc that ends exactly
    // where a line starts from joining it: the network joins by exact
    // coordinates. 1e-9 is far below any measurable cable length.
    let snap = |v: f64| (v * 1e9).round() / 1e9;
    let at = |deg: f64| Pt {
        x: snap(center.0 + radius * deg.to_radians().cos()),
        y: snap(center.1 + radius * deg.to_radians().sin()),
    };
    Some((at(start_deg), at(end_deg), (sweep.to_radians() / 4.0).tan()))
}

/// A path's vertices with its arcs drawn as short chords (display only;
/// snap points and lengths use the real vertices and arcs).
fn display_points(p: &PlanPath) -> Vec<Pt> {
    let n = p.points.len();
    if n < 2 || p.bulges.iter().all(|b| *b == 0.0) {
        return p.points.clone();
    }
    let spans = if p.closed { n } else { n - 1 };
    let mut out = vec![p.points[0]];
    for k in 0..spans {
        let bulge = p.bulges.get(k).copied().unwrap_or(0.0);
        out.extend(span_points(p.points[k], p.points[(k + 1) % n], bulge));
    }
    if p.closed {
        out.pop(); // the closing span ends on the first vertex; the UI closes it
    }
    out
}

/// Points along an arc span for drawing only (never measured): `a` excluded,
/// `b` included. A straight span gives just `[b]`.
pub fn span_points(a: Pt, b: Pt, bulge: f64) -> Vec<Pt> {
    let c = dist(a, b);
    if bulge == 0.0 || c == 0.0 {
        return vec![b];
    }
    let theta = 4.0 * bulge.atan(); // signed: positive is counter-clockwise
    let r = c / (2.0 * (theta / 2.0).sin()); // signed radius
    // Centre: from the chord midpoint along the left normal by r·cos(θ/2).
    let (mx, my) = ((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    let (ux, uy) = ((b.x - a.x) / c, (b.y - a.y) / c);
    let h = r * (theta / 2.0).cos();
    let (cx, cy) = (mx - uy * h, my + ux * h);
    let start = (a.y - cy).atan2(a.x - cx);
    let steps = ((theta.abs() / (std::f64::consts::PI / 24.0)).ceil() as usize).clamp(2, 96);
    let rr = (a.x - cx).hypot(a.y - cy);
    let mut out: Vec<Pt> = (1..steps)
        .map(|i| {
            let t = start + theta * i as f64 / steps as f64;
            Pt {
                x: cx + rr * t.cos(),
                y: cy + rr * t.sin(),
            }
        })
        .collect();
    out.push(b);
    out
}

/// `f64` with a total order, for the Dijkstra heap.
#[derive(Clone, Copy, PartialEq)]
struct OrdF64(f64);
impl Eq for OrdF64 {}
impl PartialOrd for OrdF64 {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for OrdF64 {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&o.0)
    }
}

/// A shortest walk on the network: total length in drawing units, the bulge
/// of each step (in walking direction), the nodes and the path handles used.
struct Walk {
    length: f64,
    bulges: Vec<f64>,
    nodes: Vec<usize>,
    handles: Vec<String>,
}

/// The tray network: every path vertex is a node (vertices at exactly the
/// same coordinates are one node), every span an edge.
struct Network {
    nodes: Vec<Pt>,
    /// (to, length in drawing units, bulge in this direction, path handle)
    edges: Vec<Vec<(usize, f64, f64, String)>>,
    /// Exact-coordinate lookup (bit pattern, -0.0 folded into 0.0).
    index: std::collections::HashMap<(u64, u64), usize>,
}

/// Hash key for a point: equal under `==` exactly when the keys are equal.
/// `None` for NaN, which equals nothing (so it never joins a node).
fn node_key(q: Pt) -> Option<(u64, u64)> {
    if q.x.is_nan() || q.y.is_nan() {
        return None;
    }
    Some(((q.x + 0.0).to_bits(), (q.y + 0.0).to_bits()))
}

impl Network {
    fn new(plan: &Plan, route_layers: &[&str]) -> Self {
        let mut net = Network {
            nodes: Vec::new(),
            edges: Vec::new(),
            index: std::collections::HashMap::new(),
        };
        let on_route_layer = |l: &str| route_layers.iter().any(|r| r.eq_ignore_ascii_case(l));
        for p in plan.paths.iter().filter(|p| on_route_layer(&p.layer)) {
            let n = p.points.len();
            let spans = if p.closed { n } else { n - 1 };
            for k in 0..spans {
                let (a, b) = (p.points[k], p.points[(k + 1) % n]);
                let bulge = p.bulges.get(k).copied().unwrap_or(0.0);
                let (ia, ib) = (net.node(a), net.node(b));
                if ia != ib {
                    let z = |i: usize| p.z.get(i).copied().unwrap_or(0.0);
                    let rise = z((k + 1) % n) - z(k);
                    let len = span_length(a, b, bulge).hypot(rise);
                    // Walking the span backwards mirrors the arc.
                    net.edges[ia].push((ib, len, bulge, p.handle.clone()));
                    net.edges[ib].push((ia, len, -bulge, p.handle.clone()));
                }
            }
        }
        net
    }

    fn node(&mut self, q: Pt) -> usize {
        if let Some(&i) = node_key(q).and_then(|k| self.index.get(&k)) {
            return i;
        }
        self.nodes.push(q);
        self.edges.push(Vec::new());
        let i = self.nodes.len() - 1;
        if let Some(k) = node_key(q) {
            self.index.insert(k, i);
        }
        i
    }

    fn find(&self, q: Pt) -> Option<usize> {
        self.index.get(&node_key(q)?).copied()
    }

    /// Shortest path (Dijkstra, deterministic ties) between two points that
    /// are both on the network.
    fn shortest(&self, a: Pt, b: Pt) -> Option<Walk> {
        let start = self.find(a)?;
        let goal = self.find(b)?;
        let n = self.nodes.len();
        let mut best = vec![f64::INFINITY; n];
        let mut prev: Vec<Option<(usize, f64, String)>> = vec![None; n];
        let mut done = vec![false; n];
        best[start] = 0.0;
        // Binary heap ordered by (distance, node index): the same pop order
        // as the former linear scan, so ties resolve identically.
        let mut heap = std::collections::BinaryHeap::new();
        heap.push(std::cmp::Reverse((OrdF64(0.0), start)));
        loop {
            let std::cmp::Reverse((OrdF64(d), u)) = heap.pop()?;
            if done[u] || d != best[u] {
                continue; // stale entry
            }
            if u == goal {
                break;
            }
            done[u] = true;
            for (v, len, bulge, handle) in &self.edges[u] {
                let d = best[u] + len;
                if d < best[*v] {
                    best[*v] = d;
                    prev[*v] = Some((u, *bulge, handle.clone()));
                    heap.push(std::cmp::Reverse((OrdF64(d), *v)));
                }
            }
        }
        let mut nodes = vec![goal];
        let mut handles: Vec<String> = Vec::new();
        let mut bulges = Vec::new();
        let mut cur = goal;
        while let Some((p, bulge, h)) = &prev[cur] {
            bulges.push(*bulge);
            if handles.last() != Some(h) {
                handles.push(h.clone());
            }
            nodes.push(*p);
            cur = *p;
        }
        nodes.reverse();
        handles.reverse();
        bulges.reverse();
        Some(Walk {
            length: best[goal],
            bulges,
            nodes,
            handles,
        })
    }
}

/// Trace a cable path through picked snap points. Between consecutive picks
/// the path follows the tray network (the lines and polylines on
/// `route_layers`, joined where vertices coincide) by its shortest route;
/// picks the network does not connect are joined by a straight line.
/// Coincident picks add nothing.
pub fn trace_route(
    plan: &Plan,
    route_id: &str,
    picks: &[String],
    route_layers: &[&str],
) -> Result<TracedRoute, CadError> {
    if picks.len() < 2 {
        return Err(CadError::TooFewPoints);
    }
    // A pick is a snap point, or a free point clicked anywhere on the
    // drawing (`p:x,y`, see `cablepath_app_dto::picks`).
    let points: Vec<SnapPoint> = picks
        .iter()
        .map(|id| {
            if let Some(s) = plan.find_snap_point(id) {
                return Ok(s);
            }
            cablepath_app_dto::picks::parse_free_pick(id)
                .map(|[x, y]| SnapPoint {
                    id: id.clone(),
                    at: Pt { x, y },
                    layer: String::new(),
                    tag: None,
                })
                .ok_or_else(|| CadError::UnknownSnapPoint(id.clone()))
        })
        .collect::<Result<_, _>>()?;
    let net = Network::new(plan, route_layers);

    let mut segments = Vec::new();
    let mut polyline = vec![points[0].at];
    for (n, w) in points.windows(2).enumerate() {
        let (a, b) = (&w[0], &w[1]);
        if a.at == b.at {
            continue;
        }
        let (du, how) = match net.shortest(a.at, b.at) {
            Some(Walk {
                length: len,
                bulges,
                nodes,
                handles,
            }) => {
                for (k, w) in nodes.windows(2).enumerate() {
                    let (p, q) = (net.nodes[w[0]], net.nodes[w[1]]);
                    polyline.extend(span_points(p, q, bulges[k]));
                }
                let arcs = bulges.iter().filter(|b| **b != 0.0).count();
                let arc_note = match arcs {
                    0 => String::new(),
                    1 => " (dont 1 arc)".to_string(),
                    n => format!(" (dont {n} arcs)"),
                };
                (len, format!("chemin {}{arc_note}", handles.join(" + ")))
            }
            None => {
                polyline.push(b.at);
                (dist(a.at, b.at), "ligne directe".to_string())
            }
        };
        let source = SourceRef(format!(
            "{}#{} \u{2192} {} : {how}",
            plan.file_name, a.id, b.id
        ));
        let status = match plan.scale.measure(du) {
            Ok(len) => SegmentStatus::Measured(len),
            Err(ScaleError::Uncalibrated) => SegmentStatus::Unresolved {
                reason: "unités du dessin inconnues ($INSUNITS) : à confirmer".into(),
            },
            Err(ScaleError::Unit(_)) => SegmentStatus::Unresolved {
                reason: "longueur hors plage exacte".into(),
            },
        };
        segments.push(RouteSegment {
            id: format!("L{}", n + 1),
            source,
            status,
        });
    }
    let tag = |s: &SnapPoint| s.tag.clone();
    let (from_tag, to_tag) = (tag(&points[0]), tag(&points[points.len() - 1]));
    let label = match (&from_tag, &to_tag) {
        (Some(a), Some(b)) => format!("{a} \u{2192} {b}"),
        _ => format!("Parcours {route_id}"),
    };
    Ok(TracedRoute {
        route: Route {
            id: route_id.to_string(),
            segments,
        },
        label,
        from_tag,
        to_tag,
        polyline,
    })
}

fn xy(p: Pt) -> [f64; 2] {
    [p.x, p.y]
}

/// The plan for display (no lengths in it).
pub fn plan_dto(plan: &Plan) -> cablepath_app_dto::PlanDto {
    use cablepath_app_dto::*;
    let header_label = match (plan.insunits_raw, plan.um_per_unit) {
        (Some(raw), Some(um)) => {
            let name = LinearUnit::from_um_per_unit(um).map_or("?", LinearUnit::symbol);
            format!("{name} (INSUNITS {raw})")
        }
        (Some(raw), None) => format!("inconnues (INSUNITS {raw})"),
        (None, _) => format!("inconnues ({} sans INSUNITS)", plan.dxf_version),
    };
    let units_label = match &plan.scale {
        DrawingScale::Unknown
        | DrawingScale::Units {
            origin: ScaleOrigin::FileHeader,
            ..
        } => header_label,
        DrawingScale::Units {
            unit,
            origin: ScaleOrigin::UserConfirmed,
        } => format!("{} (confirmé ; fichier : {header_label})", unit.symbol()),
        DrawingScale::Calibrated(_) => {
            format!("{} (fichier : {header_label})", plan.scale.describe())
        }
    };
    let scale_um_per_unit = match &plan.scale {
        DrawingScale::Unknown => None,
        DrawingScale::Units { unit, .. } => Some(unit.um_per_unit() as f64),
        DrawingScale::Calibrated(c) => Some(c.um_per_drawing_unit()),
    };
    let scale_kind = match &plan.scale {
        DrawingScale::Unknown => "unknown",
        DrawingScale::Units {
            origin: ScaleOrigin::FileHeader,
            ..
        } => "file_header",
        DrawingScale::Units { .. } => "user_confirmed",
        DrawingScale::Calibrated(_) => "calibrated",
    };
    let (lo, hi) = plan.extents;
    PlanDto {
        file_name: plan.file_name.clone(),
        dxf_version: plan.dxf_version.clone(),
        units_label,
        units_known: plan.scale.is_known(),
        um_per_unit: plan.um_per_unit,
        scale_um_per_unit,
        scale_kind: scale_kind.to_string(),
        layers: plan.layers.clone(),
        paths: plan
            .paths
            .iter()
            .map(|p| PlanPathDto {
                handle: p.handle.clone(),
                layer: p.layer.clone(),
                points: display_points(p).into_iter().map(xy).collect(),
                closed: p.closed,
            })
            .collect(),
        equipment: plan
            .equipment
            .iter()
            .map(|b| PlanBlockDto {
                snap_id: b.snap_id(),
                block: b.block.clone(),
                tag: b.tag.clone(),
                at: xy(b.at),
            })
            .collect(),
        texts: plan
            .texts
            .iter()
            .map(|t| PlanTextDto {
                text: t.text.clone(),
                at: xy(t.at),
                height: t.height,
            })
            .collect(),
        snaps: plan
            .snap_points()
            .into_iter()
            .map(|s| SnapDto {
                id: s.id,
                at: xy(s.at),
                layer: s.layer,
                tag: s.tag,
            })
            .collect(),
        extents: [lo.x, lo.y, hi.x, hi.y],
        unsupported_count: plan.unsupported.len() as u32,
    }
}

/// The layer that holds every annotation written by [`annotate_dxf`].
pub const ANNOTATION_LAYER: &str = "STAGEBAY-ROUTES";

/// One traced cable to draw on a copy of the drawing.
#[derive(Clone, Debug, PartialEq)]
pub struct Annotation {
    /// Path to draw, in drawing units (the traced polyline).
    pub polyline: Vec<Pt>,
    /// Text placed at the middle of the path (id, type, length...).
    pub label: String,
    /// A department's own layer (`STAGEBAY-<KEY>`) and its AutoCAD colour
    /// index; `None` draws on [`ANNOTATION_LAYER`].
    pub department: Option<(String, i16)>,
}

fn annotation_layer(a: &Annotation) -> String {
    match &a.department {
        Some((key, _)) => format!("STAGEBAY-{}", key.to_ascii_uppercase()),
        None => ANNOTATION_LAYER.to_string(),
    }
}

/// Write a copy of `source` (DXF bytes) with each annotation added on the
/// [`ANNOTATION_LAYER`] layer: one open polyline and one text per cable.
/// Pure: the original bytes are never modified, nothing touches the file
/// system. Existing entities, layers and header are kept as parsed. Text is
/// `text_height` drawing units high; a path with fewer than two points is
/// refused (nothing is invented).
pub fn annotate_dxf(
    source: &[u8],
    annotations: &[Annotation],
    text_height: f64,
) -> Result<Vec<u8>, CadError> {
    use dxf::entities::{Entity, LwPolyline, Text};
    use dxf::{LwPolylineVertex, Point};

    let mut drawing =
        Drawing::load(&mut &source[..]).map_err(|e| CadError::Parse(e.to_string()))?;
    for a in annotations {
        if a.polyline.len() < 2 {
            return Err(CadError::TooFewPoints);
        }
        let layer = annotation_layer(a);
        if !drawing.layers().any(|l| l.name == layer) {
            let mut l = dxf::tables::Layer {
                name: layer.clone(),
                ..Default::default()
            };
            if let Some((_, aci)) = &a.department
                && (1..=255).contains(aci)
            {
                l.color = dxf::Color::from_index(*aci as u8);
            }
            drawing.add_layer(l);
        }
        let poly = LwPolyline {
            vertices: a
                .polyline
                .iter()
                .map(|p| LwPolylineVertex {
                    x: p.x,
                    y: p.y,
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        let mut e = Entity::new(EntityType::LwPolyline(poly));
        e.common.layer = layer.clone();
        drawing.add_entity(e);

        let mid = midpoint(&a.polyline);
        let text = Text {
            location: Point::new(mid.x, mid.y, 0.0),
            text_height,
            value: a.label.clone(),
            ..Default::default()
        };
        let mut e = Entity::new(EntityType::Text(text));
        e.common.layer = layer;
        drawing.add_entity(e);
    }
    let mut out = Vec::new();
    drawing
        .save(&mut out)
        .map_err(|e| CadError::Write(e.to_string()))?;
    Ok(out)
}

/// The point halfway along a polyline, measured along its straight spans.
fn midpoint(points: &[Pt]) -> Pt {
    let total: f64 = points.windows(2).map(|w| dist(w[0], w[1])).sum();
    let mut left = total / 2.0;
    for w in points.windows(2) {
        let d = dist(w[0], w[1]);
        if d > 0.0 && left <= d {
            let t = left / d;
            return Pt {
                x: w[0].x + (w[1].x - w[0].x) * t,
                y: w[0].y + (w[1].y - w[0].y) * t,
            };
        }
        left -= d;
    }
    points[0]
}
