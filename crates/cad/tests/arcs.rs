//! Arcs from polyline bulges are measured, never left unresolved or guessed.
//! SYNTHETIC fixture: fixtures/synthetic/dxf/synthetic-ballroom-mm-r2018.dxf
//! (EXPECTED.md: (0,0)→(4000,0), bulge 1 to (4000,4000), →(10000,4000) =
//! 4000 + π·2000 + 6000 = 16 283.1853 mm).

use cablepath_cad::*;
use cablepath_domain::*;

const BALLROOM: &[u8] =
    include_bytes!("../../../fixtures/synthetic/dxf/synthetic-ballroom-mm-r2018.dxf");

fn vertex(plan: &Plan, x: f64, y: f64, layer: &str) -> String {
    plan.snap_points()
        .into_iter()
        .filter(|s| s.layer == layer && s.at == Pt { x, y })
        .map(|s| s.id)
        .next()
        .unwrap_or_else(|| panic!("vertex {x},{y}"))
}

#[test]
fn span_length_matches_the_hand_calculation() {
    let (a, b) = (
        Pt { x: 4000.0, y: 0.0 },
        Pt {
            x: 4000.0,
            y: 4000.0,
        },
    );
    // Bulge 1: half circle on a 4000 chord, radius 2000.
    let half = span_length(a, b, 1.0);
    assert!(
        (half - 2000.0 * std::f64::consts::PI).abs() < 1e-9,
        "{half}"
    );
    // Direction does not change the length; zero bulge is the chord.
    assert_eq!(span_length(a, b, -1.0), half);
    assert_eq!(span_length(a, b, 0.0), 4000.0);
    // Quarter circle: bulge tan(π/8), chord r·√2 -> arc r·π/2.
    let r = 1000.0;
    let q = span_length(
        Pt { x: r, y: 0.0 },
        Pt { x: 0.0, y: r },
        (std::f64::consts::PI / 8.0).tan(),
    );
    assert!((q - r * std::f64::consts::FRAC_PI_2).abs() < 1e-9, "{q}");
}

#[test]
fn span_points_stay_on_the_circle_and_end_at_b() {
    let (a, b) = (
        Pt { x: 4000.0, y: 0.0 },
        Pt {
            x: 4000.0,
            y: 4000.0,
        },
    );
    for bulge in [1.0, -1.0, 0.25] {
        let pts = span_points(a, b, bulge);
        assert_eq!(*pts.last().unwrap(), b);
        assert!(pts.len() > 2);
    }
    // Half circle bulge 1 from (4000,0) to (4000,4000): centre (4000,2000),
    // counter-clockwise, so it bulges to +x (to the right of the chord).
    let pts = span_points(a, b, 1.0);
    for p in &pts {
        let d = (p.x - 4000.0).hypot(p.y - 2000.0);
        assert!((d - 2000.0).abs() < 1e-6, "{p:?}");
        assert!(p.x >= 4000.0 - 1e-6, "{p:?}");
    }
    assert_eq!(span_points(a, b, 0.0), vec![b]);
}

#[test]
fn a_route_through_an_arc_is_measured_exactly() {
    let plan = parse_dxf(BALLROOM, "synthetic-ballroom-mm-r2018.dxf").unwrap();
    let layer = "AV-CABLE-ROUTE";
    let picks = [
        vertex(&plan, 0.0, 0.0, layer),
        vertex(&plan, 10000.0, 4000.0, layer),
    ];
    let t = trace_route(&plan, "C-ARC", &picks, &[layer]).unwrap();
    let seg = &t.route.segments[0];
    // 4000 + 2000π + 6000 mm = 16 283 185.307 µm -> 16 283 185 µm (nearest).
    assert_eq!(
        seg.status,
        SegmentStatus::Measured(Length::from_um(16_283_185))
    );
    assert!(seg.source.0.contains("(dont 1 arc)"), "{}", seg.source.0);
    // The drawn route follows the curve (more points than the 3 vertices).
    assert!(t.polyline.len() > 4, "{}", t.polyline.len());
}
