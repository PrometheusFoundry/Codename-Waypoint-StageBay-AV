//! Standalone DXF ARC entities are measured as one bulge span, never guessed.
//! SYNTHETIC drawings built in memory (no real drawing, no fixture file).

use cablepath_cad::*;
use cablepath_domain::*;
use dxf::entities::{Arc, Entity, EntityType, Line};
use dxf::enums::{AcadVersion, Units};
use dxf::{Drawing, Point, Vector};

fn arc(cx: f64, cy: f64, r: f64, a0: f64, a1: f64, normal: Vector) -> Entity {
    let mut e = Entity::new(EntityType::Arc(Arc {
        center: Point::new(cx, cy, 0.0),
        radius: r,
        start_angle: a0,
        end_angle: a1,
        normal,
        ..Default::default()
    }));
    e.common.layer = "ROUTE".into();
    e
}

fn line(x0: f64, y0: f64, x1: f64, y1: f64) -> Entity {
    let mut e = Entity::new(EntityType::Line(Line {
        p1: Point::new(x0, y0, 0.0),
        p2: Point::new(x1, y1, 0.0),
        ..Default::default()
    }));
    e.common.layer = "ROUTE".into();
    e
}

fn plan_of(entities: Vec<Entity>) -> Plan {
    let mut d = Drawing::new();
    d.header.version = AcadVersion::R2018;
    d.header.default_drawing_units = Units::Millimeters;
    for e in entities {
        d.add_entity(e);
    }
    let mut bytes = Vec::new();
    d.save(&mut bytes).unwrap();
    parse_dxf(&bytes, "synthetic-arcs.dxf").unwrap()
}

fn vertex(plan: &Plan, x: f64, y: f64) -> String {
    plan.snap_points()
        .into_iter()
        .find(|s| (s.at.x - x).abs() < 1e-6 && (s.at.y - y).abs() < 1e-6)
        .unwrap_or_else(|| panic!("vertex {x},{y}"))
        .id
}

#[test]
fn quarter_arc_becomes_a_path_with_bulge_tan_eighth_pi() {
    let (a, b, bulge) = arc_as_span((1000.0, 1000.0), 1000.0, 270.0, 0.0, (0.0, 0.0, 1.0)).unwrap();
    assert_eq!((a.x, a.y), (1000.0, 0.0), "endpoint noise is rounded away");
    assert_eq!((b.x, b.y), (2000.0, 1000.0));
    assert!((bulge - (std::f64::consts::PI / 8.0).tan()).abs() < 1e-12);
    let len = span_length(a, b, bulge);
    assert!(
        (len - 1000.0 * std::f64::consts::FRAC_PI_2).abs() < 1e-9,
        "{len}"
    );
}

#[test]
fn sweep_wraps_through_zero_and_major_arcs_are_measured() {
    // 350° -> 10° is a 20° sweep, not -340°.
    let (a, b, bulge) = arc_as_span((0.0, 0.0), 100.0, 350.0, 10.0, (0.0, 0.0, 1.0)).unwrap();
    let want = 100.0 * 20.0_f64.to_radians();
    assert!((span_length(a, b, bulge) - want).abs() < 1e-9);
    // 270° sweep: bulge 1.0 * tan(270°/4) > 1; arc length r * 3π/2.
    let (a, b, bulge) = arc_as_span((0.0, 0.0), 100.0, 0.0, 270.0, (0.0, 0.0, 1.0)).unwrap();
    let want = 100.0 * 1.5 * std::f64::consts::PI;
    assert!((span_length(a, b, bulge) - want).abs() < 1e-9);
}

#[test]
fn degenerate_or_unplaceable_arcs_are_refused_not_guessed() {
    let up = (0.0, 0.0, 1.0);
    assert!(
        arc_as_span((0.0, 0.0), 0.0, 0.0, 90.0, up).is_none(),
        "zero radius"
    );
    assert!(
        arc_as_span((0.0, 0.0), -5.0, 0.0, 90.0, up).is_none(),
        "negative radius"
    );
    assert!(
        arc_as_span((0.0, 0.0), 5.0, 30.0, 30.0, up).is_none(),
        "empty sweep"
    );
    assert!(
        arc_as_span((0.0, 0.0), 5.0, 0.0, 360.0, up).is_none(),
        "full turn"
    );
    assert!(
        arc_as_span((0.0, 0.0), f64::NAN, 0.0, 90.0, up).is_none(),
        "NaN radius"
    );
    assert!(
        arc_as_span((f64::INFINITY, 0.0), 5.0, 0.0, 90.0, up).is_none(),
        "inf centre"
    );
    assert!(
        arc_as_span((0.0, 0.0), 5.0, 0.0, f64::NAN, up).is_none(),
        "NaN angle"
    );
    assert!(
        arc_as_span((0.0, 0.0), 5.0, 0.0, 90.0, (0.0, 0.0, -1.0)).is_none(),
        "mirrored OCS"
    );
    assert!(
        arc_as_span((0.0, 0.0), 5.0, 0.0, 90.0, (1.0, 0.0, 0.0)).is_none(),
        "tilted plane"
    );
}

#[test]
fn a_route_over_a_line_then_an_arc_entity_is_measured_exactly() {
    // Line (0,0)->(1000,0), then a quarter arc to (2000,1000), then a line up.
    let plan = plan_of(vec![
        line(0.0, 0.0, 1000.0, 0.0),
        arc(1000.0, 1000.0, 1000.0, 270.0, 0.0, Vector::z_axis()),
        line(2000.0, 1000.0, 2000.0, 3000.0),
    ]);
    assert!(plan.unsupported.is_empty(), "{:?}", plan.unsupported);
    assert_eq!(plan.paths.len(), 3);
    let picks = [vertex(&plan, 0.0, 0.0), vertex(&plan, 2000.0, 3000.0)];
    let t = trace_route(&plan, "C-ARC-ENT", &picks, &["ROUTE"]).unwrap();
    // 1000 + 1000·π/2 + 2000 mm = 4 570 796.327 µm -> 4 570 796 µm (nearest).
    assert_eq!(
        t.route.segments[0].status,
        SegmentStatus::Measured(Length::from_um(4_570_796))
    );
    assert!(t.route.segments[0].source.0.contains("(dont 1 arc)"));
}

#[test]
fn a_mirrored_arc_stays_reported_as_unsupported() {
    let plan = plan_of(vec![
        line(0.0, 0.0, 10.0, 0.0),
        arc(0.0, 0.0, 10.0, 0.0, 90.0, Vector::new(0.0, 0.0, -1.0)),
    ]);
    assert_eq!(plan.paths.len(), 1);
    assert_eq!(plan.unsupported.len(), 1);
    assert_eq!(plan.unsupported[0].kind, "Arc (not measurable)");
}
