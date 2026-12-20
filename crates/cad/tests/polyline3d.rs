//! LINEs and 3D polylines are measured in 3D (their rise counts), flat ones
//! are unchanged. SYNTHETIC drawings built in memory.

use cablepath_cad::*;
use cablepath_domain::*;
use dxf::entities::{Entity, EntityType, Line, Polyline, Vertex};
use dxf::enums::{AcadVersion, Units};
use dxf::{Drawing, Point};

fn plan_of(build: impl FnOnce(&mut Drawing)) -> Plan {
    let mut d = Drawing::new();
    d.header.version = AcadVersion::R2018;
    d.header.default_drawing_units = Units::Millimeters;
    build(&mut d);
    let mut bytes = Vec::new();
    d.save(&mut bytes).unwrap();
    parse_dxf(&bytes, "synthetic-3d.dxf").unwrap()
}

fn poly3d(d: &mut Drawing, pts: &[(f64, f64, f64)]) {
    let mut p = Polyline::default();
    p.set_is_3d_polyline(true);
    for &(x, y, z) in pts {
        p.add_vertex(d, Vertex::new(Point::new(x, y, z)));
    }
    let mut e = Entity::new(EntityType::Polyline(p));
    e.common.layer = "ROUTE".into();
    d.add_entity(e);
}

fn line(d: &mut Drawing, a: (f64, f64, f64), b: (f64, f64, f64)) {
    let mut e = Entity::new(EntityType::Line(Line {
        p1: Point::new(a.0, a.1, a.2),
        p2: Point::new(b.0, b.1, b.2),
        ..Default::default()
    }));
    e.common.layer = "ROUTE".into();
    d.add_entity(e);
}

fn ends(plan: &Plan) -> [String; 2] {
    let s = plan.snap_points();
    [s.first().unwrap().id.clone(), s.last().unwrap().id.clone()]
}

fn um(plan: &Plan) -> i64 {
    let t = trace_route(plan, "C", &ends(plan), &["ROUTE"]).unwrap();
    match t.route.segments[0].status {
        SegmentStatus::Measured(l) => l.um(),
        ref other => panic!("{other:?}"),
    }
}

#[test]
fn a_3d_polyline_counts_its_rise() {
    // (0,0,0) -> (3,4,12): plan 5, rise 12, length 13 mm.
    let plan = plan_of(|d| poly3d(d, &[(0.0, 0.0, 0.0), (3.0, 4.0, 12.0)]));
    assert_eq!(plan.paths.len(), 1);
    assert_eq!(plan.paths[0].z, vec![0.0, 12.0]);
    assert_eq!(um(&plan), 13_000);
}

#[test]
fn a_flat_3d_polyline_is_its_plan_length() {
    let plan = plan_of(|d| poly3d(d, &[(0.0, 0.0, 7.0), (3.0, 4.0, 7.0)]));
    assert_eq!(um(&plan), 5_000);
}

#[test]
fn a_sloped_line_counts_its_rise_and_a_flat_one_does_not() {
    let sloped = plan_of(|d| line(d, (0.0, 0.0, 0.0), (3.0, 4.0, 12.0)));
    assert_eq!(um(&sloped), 13_000);
    let flat = plan_of(|d| line(d, (0.0, 0.0, 0.0), (3.0, 4.0, 0.0)));
    assert_eq!(um(&flat), 5_000);
}

#[test]
fn rises_add_along_a_multi_vertex_polyline() {
    // 5 mm plan + 12 rise = 13, then 5 mm plan + 12 drop = 13.
    let plan = plan_of(|d| poly3d(d, &[(0.0, 0.0, 0.0), (3.0, 4.0, 12.0), (6.0, 8.0, 0.0)]));
    assert_eq!(um(&plan), 26_000);
}
