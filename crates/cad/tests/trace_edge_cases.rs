//! Edge cases for the DXF adapter and route tracing in `crates/cad/src/lib.rs`:
//! declared vs missing units (scale never assumed), layer filtering, arcs and
//! bulges, reverse-trace symmetry, duplicate/coincident points and caps.
//! Synthetic geometry only (hand-built `Plan`s and tiny inline DXF text).
use cablepath_cad::*;
use cablepath_domain::*;
use std::f64::consts::PI;

const TRAY: &[&str] = &["TRAY"];

fn mm_scale() -> DrawingScale {
    DrawingScale::Units {
        unit: LinearUnit::Millimetre,
        origin: ScaleOrigin::UserConfirmed,
    }
}

fn path(handle: &str, layer: &str, pts: &[(f64, f64)], bulges: &[f64], closed: bool) -> PlanPath {
    PlanPath {
        handle: handle.into(),
        layer: layer.into(),
        points: pts.iter().map(|&(x, y)| Pt { x, y }).collect(),
        bulges: bulges.to_vec(),
        z: Vec::new(),
        closed,
    }
}

fn plan_with(scale: DrawingScale, paths: Vec<PlanPath>, equipment: Vec<PlanBlock>) -> Plan {
    let zero = Pt { x: 0.0, y: 0.0 };
    Plan {
        file_name: "synthetic.dxf".into(),
        dxf_version: "test".into(),
        insunits_raw: None,
        um_per_unit: None,
        scale,
        layers: vec![],
        paths,
        equipment,
        texts: vec![],
        unsupported: vec![],
        extents: (zero, zero),
    }
}

fn block(handle: &str, tag: Option<&str>, x: f64, y: f64) -> PlanBlock {
    PlanBlock {
        handle: handle.into(),
        layer: "EQ".into(),
        block: "BOX".into(),
        tag: tag.map(String::from),
        attributes: vec![],
        at: Pt { x, y },
    }
}

fn v(handle: &str, i: usize) -> String {
    format!("v:{handle}:{i}")
}

fn total_um(t: &TracedRoute) -> i64 {
    t.route
        .segments
        .iter()
        .map(|s| match &s.status {
            SegmentStatus::Measured(l) => l.um(),
            SegmentStatus::Unresolved { reason } => panic!("unresolved: {reason}"),
        })
        .sum()
}

/// (0,0)->(4000,0) straight, bulge 1 (half circle, r = 2000) to (4000,4000),
/// then straight to (10000,4000). Same as the ballroom fixture, hand-built.
fn ballroom_plan() -> Plan {
    plan_with(
        mm_scale(),
        vec![path(
            "H1",
            "TRAY",
            &[
                (0.0, 0.0),
                (4000.0, 0.0),
                (4000.0, 4000.0),
                (10000.0, 4000.0),
            ],
            &[0.0, 1.0, 0.0, 0.0],
            false,
        )],
        vec![],
    )
}

// ---------- arcs / bulges ----------

#[test]
fn span_length_zero_chord_is_zero_even_with_a_bulge() {
    let p = Pt { x: 5.0, y: 5.0 };
    assert_eq!(span_length(p, p, 0.0), 0.0);
    assert_eq!(span_length(p, p, 1.0), 0.0);
    assert_eq!(span_length(p, p, -3.0), 0.0);
}

#[test]
fn span_length_half_circle_is_pi_r_for_either_sign() {
    // chord 2 -> r = 1 -> half circle = pi.
    let (a, b) = (Pt { x: 0.0, y: 0.0 }, Pt { x: 2.0, y: 0.0 });
    assert!((span_length(a, b, 1.0) - PI).abs() < 1e-12);
    assert!((span_length(a, b, -1.0) - PI).abs() < 1e-12);
    // Swapping the ends changes nothing.
    assert!((span_length(b, a, 1.0) - PI).abs() < 1e-12);
}

#[test]
fn span_length_major_arc_270_degrees() {
    // r = 1000, 270 deg: bulge tan(3pi/8) = 1 + sqrt(2); chord = r*sqrt(2);
    // arc = r * 3pi/2 = 1500 pi mm.
    let r = 1000.0;
    let bulge = (3.0 * PI / 8.0).tan();
    assert!((bulge - (1.0 + 2f64.sqrt())).abs() < 1e-12);
    let (a, b) = (Pt { x: r, y: 0.0 }, Pt { x: 0.0, y: r });
    let l = span_length(a, b, bulge);
    assert!((l - 1.5 * PI * r).abs() < 1e-9, "{l}");
    // Longer than the minor arc on the same chord (bulge tan(pi/8)).
    assert!(l > span_length(a, b, (PI / 8.0).tan()));
}

#[test]
fn span_length_tiny_bulge_is_almost_the_chord_and_never_shorter() {
    let (a, b) = (Pt { x: 0.0, y: 0.0 }, Pt { x: 1000.0, y: 0.0 });
    let l = span_length(a, b, 1e-9);
    assert!(l >= 1000.0 && l - 1000.0 < 1e-6, "{l}");
}

#[test]
fn span_length_increases_with_bulge_magnitude() {
    let (a, b) = (Pt { x: 0.0, y: 0.0 }, Pt { x: 1000.0, y: 0.0 });
    let mut prev = 1000.0;
    for bulge in [0.1, 0.25, 0.5, 1.0, 2.0, 5.0] {
        let l = span_length(a, b, bulge);
        assert!(l > prev, "bulge {bulge}: {l} <= {prev}");
        prev = l;
    }
}

#[test]
fn span_points_negative_bulge_sits_on_the_other_side_of_the_chord() {
    // Chord (4000,0)->(4000,4000): bulge +1 goes to +x, bulge -1 to -x.
    let (a, b) = (
        Pt { x: 4000.0, y: 0.0 },
        Pt {
            x: 4000.0,
            y: 4000.0,
        },
    );
    for p in span_points(a, b, -1.0) {
        assert!(p.x <= 4000.0 + 1e-6, "{p:?}");
        let d = (p.x - 4000.0).hypot(p.y - 2000.0);
        assert!((d - 2000.0).abs() < 1e-6, "{p:?}");
    }
    assert!(span_points(a, b, -1.0).iter().any(|p| p.x < 3000.0));
    assert!(span_points(a, b, 1.0).iter().any(|p| p.x > 5000.0));
}

#[test]
fn span_points_zero_chord_and_zero_bulge_are_just_the_end() {
    let p = Pt { x: 1.0, y: 1.0 };
    assert_eq!(span_points(p, p, 1.0), vec![p]);
    let q = Pt { x: 2.0, y: 1.0 };
    assert_eq!(span_points(p, q, 0.0), vec![q]);
}

#[test]
fn trace_through_an_arc_forward_and_backward_is_the_same_length() {
    let plan = ballroom_plan();
    let fwd = trace_route(&plan, "F", &[v("H1", 0), v("H1", 3)], TRAY).unwrap();
    let bwd = trace_route(&plan, "B", &[v("H1", 3), v("H1", 0)], TRAY).unwrap();
    // 4000 + 2000*pi + 6000 mm = 16 283.185307... mm = 16 283 185 um (rounded).
    assert_eq!(total_um(&fwd), 16_283_185);
    assert_eq!(total_um(&bwd), 16_283_185);
    assert_eq!(fwd.route.segments.len(), 1);
    assert!(
        matches!(&fwd.route.segments[0].source, SourceRef(s) if s.contains("dont 1 arc")),
        "{:?}",
        fwd.route.segments[0].source
    );
}

#[test]
fn the_arc_leg_alone_is_pi_r_in_both_directions_and_keeps_its_side() {
    let plan = ballroom_plan();
    // 2000*pi mm = 6283.185307 mm = 6 283 185 um.
    let fwd = trace_route(&plan, "F", &[v("H1", 1), v("H1", 2)], TRAY).unwrap();
    let bwd = trace_route(&plan, "B", &[v("H1", 2), v("H1", 1)], TRAY).unwrap();
    assert_eq!(total_um(&fwd), 6_283_185);
    assert_eq!(total_um(&bwd), 6_283_185);
    // Walking back mirrors the bulge, so the drawn arc stays on the +x side.
    for t in [&fwd, &bwd] {
        let inner: Vec<_> = t
            .polyline
            .iter()
            .filter(|p| p.y > 1.0 && p.y < 3999.0)
            .collect();
        assert!(!inner.is_empty());
        for p in inner {
            assert!(p.x > 4000.0, "{p:?}");
            let d = (p.x - 4000.0).hypot(p.y - 2000.0);
            assert!((d - 2000.0).abs() < 1e-6, "{p:?}");
        }
    }
}

#[test]
fn negative_bulge_arc_measures_the_same_as_positive() {
    let mk = |bulge: f64| {
        plan_with(
            mm_scale(),
            vec![path(
                "N",
                "TRAY",
                &[(0.0, 0.0), (2000.0, 0.0)],
                &[bulge, 0.0],
                false,
            )],
            vec![],
        )
    };
    let l = |b: f64| total_um(&trace_route(&mk(b), "R", &[v("N", 0), v("N", 1)], TRAY).unwrap());
    // chord 2000, half circle r=1000: pi*1000 mm = 3 141 592.65 um -> 3 141 593.
    assert_eq!(l(1.0), 3_141_593);
    assert_eq!(l(-1.0), 3_141_593);
    assert_eq!(l(0.0), 2_000_000);
}

#[test]
fn closed_path_closing_span_uses_the_last_bulge_and_shortest_side_wins() {
    // Square 1000 x 1000, closing span (0,1000)->(0,0) is a half circle
    // (bulge 1): pi*500 = 1570.796 mm. Going 0 -> 3 directly via that arc
    // (1570.796) beats the three straight sides (3000).
    let plan = plan_with(
        mm_scale(),
        vec![path(
            "SQ",
            "TRAY",
            &[(0.0, 0.0), (1000.0, 0.0), (1000.0, 1000.0), (0.0, 1000.0)],
            &[0.0, 0.0, 0.0, 1.0],
            true,
        )],
        vec![],
    );
    let t = trace_route(&plan, "R", &[v("SQ", 0), v("SQ", 3)], TRAY).unwrap();
    // 500*pi mm = 1570.7963267948966 mm -> 1 570 796 um.
    assert_eq!(total_um(&t), 1_570_796);
    // Opposite corner: two equal straight ways of 2000 mm; the tie is resolved
    // the same way on every run.
    let a = trace_route(&plan, "R", &[v("SQ", 0), v("SQ", 2)], TRAY).unwrap();
    let b = trace_route(&plan, "R", &[v("SQ", 0), v("SQ", 2)], TRAY).unwrap();
    assert_eq!(a, b);
    assert!(total_um(&a) <= 2_000_000);
}

#[test]
fn missing_bulge_entries_are_straight_spans() {
    // bulges shorter than points: the unwrap_or(0.0) path, never a panic.
    let plan = plan_with(
        mm_scale(),
        vec![path(
            "S",
            "TRAY",
            &[(0.0, 0.0), (1000.0, 0.0), (1000.0, 500.0)],
            &[],
            false,
        )],
        vec![],
    );
    let t = trace_route(&plan, "R", &[v("S", 0), v("S", 2)], TRAY).unwrap();
    assert_eq!(total_um(&t), 1_500_000);
}

// ---------- reverse symmetry on a mixed network ----------

#[test]
fn reverse_trace_over_a_branching_network_is_symmetric() {
    // Two joined paths sharing the vertex (1000,0):
    //   P1: (0,0)-(1000,0)         P2: (1000,0)-(1000,2000)-(3000,2000)
    let plan = plan_with(
        mm_scale(),
        vec![
            path(
                "P1",
                "TRAY",
                &[(0.0, 0.0), (1000.0, 0.0)],
                &[0.0, 0.0],
                false,
            ),
            path(
                "P2",
                "TRAY",
                &[(1000.0, 0.0), (1000.0, 2000.0), (3000.0, 2000.0)],
                &[0.0, 0.0, 0.0],
                false,
            ),
        ],
        vec![],
    );
    let f = trace_route(&plan, "F", &[v("P1", 0), v("P2", 2)], TRAY).unwrap();
    let b = trace_route(&plan, "B", &[v("P2", 2), v("P1", 0)], TRAY).unwrap();
    // 1000 + 2000 + 2000 = 5000 mm.
    assert_eq!(total_um(&f), 5_000_000);
    assert_eq!(total_um(&b), 5_000_000);
    // The drawn polyline of the reverse is the forward one reversed.
    let mut rev = b.polyline.clone();
    rev.reverse();
    assert_eq!(f.polyline, rev);
}

#[test]
fn multi_pick_route_total_equals_the_sum_of_its_legs_in_both_directions() {
    let plan = ballroom_plan();
    let picks = [v("H1", 0), v("H1", 1), v("H1", 2), v("H1", 3)];
    let fwd = trace_route(&plan, "F", &picks, TRAY).unwrap();
    let mut rp = picks.to_vec();
    rp.reverse();
    let bwd = trace_route(&plan, "B", &rp, TRAY).unwrap();
    assert_eq!(fwd.route.segments.len(), 3);
    let ids: Vec<_> = fwd.route.segments.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["L1", "L2", "L3"]);
    // 4000 mm + 6 283 185 um + 6000 mm; each leg rounded once.
    assert_eq!(total_um(&fwd), 4_000_000 + 6_283_185 + 6_000_000);
    assert_eq!(total_um(&fwd), total_um(&bwd));
}

// ---------- coincident picks, duplicate vertices ----------

#[test]
fn coincident_picks_add_no_segment_and_no_length() {
    let plan = ballroom_plan();
    let t = trace_route(&plan, "R", &[v("H1", 0), v("H1", 0), v("H1", 1)], TRAY).unwrap();
    assert_eq!(t.route.segments.len(), 1);
    assert_eq!(total_um(&t), 4_000_000);
}

#[test]
fn all_picks_at_one_place_give_an_empty_route_that_calculate_refuses() {
    let plan = ballroom_plan();
    let t = trace_route(&plan, "R", &[v("H1", 0), v("H1", 0)], TRAY).unwrap();
    assert!(t.route.segments.is_empty());
    let r = calculate(&CalculationInput {
        route: &t.route,
        rules: &[],
        slack: None,
        catalog: None,
        policy: SelectionPolicy::SmallestAtLeastRequired,
    });
    assert_eq!(r.required_length, None);
    assert!(r.findings.iter().any(|f| f.code == "ROUTE_EMPTY"));
}

#[test]
fn a_free_pick_on_a_vertex_is_the_same_point_as_the_vertex() {
    let plan = ballroom_plan();
    let t = trace_route(
        &plan,
        "R",
        &[v("H1", 0), "p:0,0".to_string(), v("H1", 1)],
        TRAY,
    )
    .unwrap();
    assert_eq!(t.route.segments.len(), 1);
    assert_eq!(total_um(&t), 4_000_000);
}

#[test]
fn duplicate_consecutive_vertices_create_no_self_edge_and_no_extra_length() {
    let plan = plan_with(
        mm_scale(),
        vec![path(
            "D",
            "TRAY",
            &[(0.0, 0.0), (0.0, 0.0), (1000.0, 0.0)],
            &[0.0, 0.0, 0.0],
            false,
        )],
        vec![],
    );
    // Vertex 0 and 1 are the same node; both reach vertex 2 in 1000 mm.
    for from in [0, 1] {
        let t = trace_route(&plan, "R", &[v("D", from), v("D", 2)], TRAY).unwrap();
        assert_eq!(total_um(&t), 1_000_000, "from {from}");
    }
    // The two coincident vertices are one place: no segment between them.
    let t = trace_route(&plan, "R", &[v("D", 0), v("D", 1)], TRAY).unwrap();
    assert!(t.route.segments.is_empty());
}

#[test]
fn zero_length_path_never_lets_a_cable_through_for_free_between_different_points() {
    // A zero-length LINE (both ends equal) joins nothing: tracing between two
    // different off-network points stays a measured direct line.
    let plan = plan_with(
        mm_scale(),
        vec![path(
            "Z",
            "TRAY",
            &[(0.0, 0.0), (0.0, 0.0)],
            &[0.0, 0.0],
            false,
        )],
        vec![],
    );
    let t = trace_route(
        &plan,
        "R",
        &["p:0,0".to_string(), "p:3000,4000".to_string()],
        TRAY,
    )
    .unwrap();
    // 3-4-5: exactly 5000 mm, direct.
    assert_eq!(total_um(&t), 5_000_000);
    assert!(
        matches!(&t.route.segments[0].source, SourceRef(s) if s.contains("ligne directe")),
        "{:?}",
        t.route.segments[0].source
    );
}

// ---------- layer filter ----------

fn two_layer_plan() -> Plan {
    // Tray goes the long way round (6000 mm), the wall layer is a direct
    // 2000 mm shortcut between the same two ends.
    plan_with(
        mm_scale(),
        vec![
            path(
                "T",
                "TRAY",
                &[(0.0, 0.0), (0.0, 2000.0), (2000.0, 2000.0), (2000.0, 0.0)],
                &[0.0, 0.0, 0.0, 0.0],
                false,
            ),
            path(
                "W",
                "WALL",
                &[(0.0, 0.0), (2000.0, 0.0)],
                &[0.0, 0.0],
                false,
            ),
        ],
        vec![],
    )
}

#[test]
fn only_the_requested_layers_form_the_network() {
    let plan = two_layer_plan();
    let picks = ["p:0,0".to_string(), "p:2000,0".to_string()];
    // Tray only: 2000 + 2000 + 2000 = 6000 mm.
    let t = trace_route(&plan, "R", &picks, TRAY).unwrap();
    assert_eq!(total_um(&t), 6_000_000);
    // Wall only: 2000 mm.
    let w = trace_route(&plan, "R", &picks, &["WALL"]).unwrap();
    assert_eq!(total_um(&w), 2_000_000);
    // Both layers: the shortcut wins -> 2000 mm.
    let both = trace_route(&plan, "R", &picks, &["TRAY", "WALL"]).unwrap();
    assert_eq!(total_um(&both), 2_000_000);
}

#[test]
fn layer_names_match_case_insensitively() {
    let plan = two_layer_plan();
    let picks = ["p:0,0".to_string(), "p:2000,0".to_string()];
    let t = trace_route(&plan, "R", &picks, &["tray"]).unwrap();
    assert_eq!(total_um(&t), 6_000_000);
}

#[test]
fn no_route_layers_or_an_unknown_layer_means_a_direct_line_never_a_guess() {
    let plan = two_layer_plan();
    let picks = ["p:0,0".to_string(), "p:2000,0".to_string()];
    for layers in [&[][..], &["NOPE"][..], &["TRA"][..]] {
        let t = trace_route(&plan, "R", &picks, layers).unwrap();
        assert_eq!(total_um(&t), 2_000_000, "{layers:?}");
        assert!(
            matches!(&t.route.segments[0].source, SourceRef(s) if s.contains("ligne directe")),
            "{layers:?}"
        );
    }
}

#[test]
fn disconnected_tray_islands_fall_back_to_a_direct_line() {
    let plan = plan_with(
        mm_scale(),
        vec![
            path(
                "A",
                "TRAY",
                &[(0.0, 0.0), (1000.0, 0.0)],
                &[0.0, 0.0],
                false,
            ),
            path(
                "B",
                "TRAY",
                &[(5000.0, 0.0), (6000.0, 0.0)],
                &[0.0, 0.0],
                false,
            ),
        ],
        vec![],
    );
    let t = trace_route(&plan, "R", &[v("A", 0), v("B", 1)], TRAY).unwrap();
    // Not 1000 + 1000; the straight line between the picks: 6000 mm, labelled.
    assert_eq!(total_um(&t), 6_000_000);
    assert!(matches!(&t.route.segments[0].source, SourceRef(s) if s.contains("ligne directe")));
}

#[test]
fn near_miss_vertices_do_not_join() {
    // Nodes join only at exactly equal coordinates: 0.001 mm apart is a gap.
    let plan = plan_with(
        mm_scale(),
        vec![
            path(
                "A",
                "TRAY",
                &[(0.0, 0.0), (1000.0, 0.0)],
                &[0.0, 0.0],
                false,
            ),
            path(
                "B",
                "TRAY",
                &[(1000.001, 0.0), (2000.0, 0.0)],
                &[0.0, 0.0],
                false,
            ),
        ],
        vec![],
    );
    let t = trace_route(&plan, "R", &[v("A", 0), v("B", 1)], TRAY).unwrap();
    assert!(matches!(&t.route.segments[0].source, SourceRef(s) if s.contains("ligne directe")));
    assert_eq!(total_um(&t), 2_000_000);
}

// ---------- equipment picks and labels ----------

#[test]
fn block_picks_label_the_route_when_both_ends_have_tags() {
    let plan = plan_with(
        mm_scale(),
        vec![path(
            "A",
            "TRAY",
            &[(0.0, 0.0), (1000.0, 0.0)],
            &[0.0, 0.0],
            false,
        )],
        vec![
            block("E1", Some("RACK-1"), 0.0, 0.0),
            block("E2", Some("SPK-9"), 1000.0, 0.0),
        ],
    );
    let t = trace_route(&plan, "C-1", &["b:E1".into(), "b:E2".into()], TRAY).unwrap();
    assert_eq!(t.label, "RACK-1 \u{2192} SPK-9");
    assert_eq!(t.from_tag.as_deref(), Some("RACK-1"));
    assert_eq!(t.to_tag.as_deref(), Some("SPK-9"));
    assert_eq!(total_um(&t), 1_000_000);
    // Reverse: same length, labels swapped.
    let r = trace_route(&plan, "C-2", &["b:E2".into(), "b:E1".into()], TRAY).unwrap();
    assert_eq!(r.label, "SPK-9 \u{2192} RACK-1");
    assert_eq!(total_um(&r), 1_000_000);
}

#[test]
fn a_route_with_one_untagged_end_gets_the_generic_label() {
    let plan = plan_with(
        mm_scale(),
        vec![path(
            "A",
            "TRAY",
            &[(0.0, 0.0), (1000.0, 0.0)],
            &[0.0, 0.0],
            false,
        )],
        vec![
            block("E1", Some("RACK-1"), 0.0, 0.0),
            block("E2", None, 1000.0, 0.0),
        ],
    );
    let t = trace_route(&plan, "C-7", &["b:E1".into(), "b:E2".into()], TRAY).unwrap();
    assert_eq!(t.label, "Parcours C-7");
    assert_eq!(t.to_tag, None);
}

// ---------- bad picks ----------

#[test]
fn too_few_and_unknown_picks_are_refused() {
    let plan = ballroom_plan();
    assert_eq!(
        trace_route(&plan, "R", &[], TRAY),
        Err(CadError::TooFewPoints)
    );
    assert_eq!(
        trace_route(&plan, "R", &[v("H1", 0)], TRAY),
        Err(CadError::TooFewPoints)
    );
    assert_eq!(
        trace_route(&plan, "R", &[v("H1", 0), v("H1", 99)], TRAY),
        Err(CadError::UnknownSnapPoint("v:H1:99".into()))
    );
    assert_eq!(
        trace_route(&plan, "R", &[v("NOPE", 0), v("H1", 0)], TRAY),
        Err(CadError::UnknownSnapPoint("v:NOPE:0".into()))
    );
    // Malformed or non-finite free picks are unknown snap points, not (0,0).
    for bad in ["p:", "p:1", "p:a,b", "p:NaN,0", "p:inf,0", "q:1,2", ""] {
        assert_eq!(
            trace_route(&plan, "R", &[v("H1", 0), bad.to_string()], TRAY),
            Err(CadError::UnknownSnapPoint(bad.to_string())),
            "{bad:?}"
        );
    }
}

#[test]
fn the_error_for_an_unknown_pick_is_reported_before_any_leg_is_traced() {
    let plan = ballroom_plan();
    let e = trace_route(
        &plan,
        "R",
        &[v("H1", 0), v("H1", 1), "zzz".to_string()],
        TRAY,
    );
    assert_eq!(e, Err(CadError::UnknownSnapPoint("zzz".into())));
}

// ---------- scale: never assumed ----------

#[test]
fn an_unknown_scale_leaves_every_leg_unresolved_and_calculate_gives_no_length() {
    let plan = plan_with(
        DrawingScale::Unknown,
        vec![path(
            "A",
            "TRAY",
            &[(0.0, 0.0), (1000.0, 0.0)],
            &[0.0, 0.0],
            false,
        )],
        vec![],
    );
    let t = trace_route(&plan, "R", &[v("A", 0), v("A", 1)], TRAY).unwrap();
    assert_eq!(t.route.segments.len(), 1);
    assert!(matches!(
        &t.route.segments[0].status,
        SegmentStatus::Unresolved { reason } if reason.contains("INSUNITS")
    ));
    let cat = StockCatalog {
        revision: "C".into(),
        lengths: vec![Length::from_um(1_000_000_000)],
    };
    let r = calculate(&CalculationInput {
        route: &t.route,
        rules: &[],
        slack: None,
        catalog: Some(&cat),
        policy: SelectionPolicy::JoinFewest,
    });
    assert_eq!(r.measured_path, None);
    assert_eq!(r.required_length, None);
    assert_eq!(r.stock, StockSelection::Unresolved);
    assert_eq!(r.unresolved_segments.len(), 1);
}

#[test]
fn the_same_drawing_measures_differently_per_confirmed_unit() {
    // 1000 drawing units: mm -> 1 m, cm -> 10 m, inch -> 25.4 m, foot -> 304.8 m.
    let mk = |unit| {
        plan_with(
            DrawingScale::Units {
                unit,
                origin: ScaleOrigin::UserConfirmed,
            },
            vec![path(
                "A",
                "TRAY",
                &[(0.0, 0.0), (1000.0, 0.0)],
                &[0.0, 0.0],
                false,
            )],
            vec![],
        )
    };
    let l = |unit| total_um(&trace_route(&mk(unit), "R", &[v("A", 0), v("A", 1)], TRAY).unwrap());
    assert_eq!(l(LinearUnit::Millimetre), 1_000_000);
    assert_eq!(l(LinearUnit::Centimetre), 10_000_000);
    assert_eq!(l(LinearUnit::Inch), 25_400_000);
    assert_eq!(l(LinearUnit::Foot), 304_800_000);
}

#[test]
fn an_out_of_range_leg_is_unresolved_not_clamped() {
    // 1e13 mm = 1e16 um > 2^53: refused. 9e12 mm = 9e15 um: still exact.
    let plan = plan_with(mm_scale(), vec![], vec![]);
    let over = trace_route(&plan, "R", &["p:0,0".into(), "p:1e13,0".into()], TRAY).unwrap();
    assert!(matches!(
        &over.route.segments[0].status,
        SegmentStatus::Unresolved { reason } if reason.contains("plage")
    ));
    let ok = trace_route(&plan, "R", &["p:0,0".into(), "p:9e12,0".into()], TRAY).unwrap();
    assert_eq!(total_um(&ok), 9_000_000_000_000_000);
}

#[test]
fn a_calibrated_scale_is_used_instead_of_the_header() {
    // 1000 drawing units known to be 2 m: 1 du = 2000 um.
    let cal = Calibration {
        drawing_distance: 1000.0,
        known: Length::from_um(2_000_000),
        entered: "2 m".into(),
        points: [(0.0, 0.0), (1000.0, 0.0)],
    };
    let plan = plan_with(
        DrawingScale::Calibrated(cal),
        vec![path(
            "A",
            "TRAY",
            &[(0.0, 0.0), (500.0, 0.0)],
            &[0.0, 0.0],
            false,
        )],
        vec![],
    );
    let t = trace_route(&plan, "R", &[v("A", 0), v("A", 1)], TRAY).unwrap();
    assert_eq!(total_um(&t), 1_000_000);
}

// ---------- DXF header units: declared vs missing ----------

fn dxf(acadver: &str, insunits: Option<i32>, entities: &str) -> Vec<u8> {
    let mut s = String::new();
    s.push_str("  0\nSECTION\n  2\nHEADER\n  9\n$ACADVER\n  1\n");
    s.push_str(acadver);
    s.push('\n');
    if let Some(u) = insunits {
        s.push_str(&format!("  9\n$INSUNITS\n 70\n{u}\n"));
    }
    s.push_str("  0\nENDSEC\n  0\nSECTION\n  2\nENTITIES\n");
    s.push_str(entities);
    s.push_str("  0\nENDSEC\n  0\nEOF\n");
    s.into_bytes()
}

fn line(handle: &str, layer: &str, x1: f64, y1: f64, x2: f64, y2: f64) -> String {
    format!(
        "  0\nLINE\n  5\n{handle}\n  8\n{layer}\n 10\n{x1}\n 20\n{y1}\n 30\n0.0\n 11\n{x2}\n 21\n{y2}\n 31\n0.0\n"
    )
}

#[test]
fn declared_units_become_the_header_scale_and_missing_units_stay_unknown() {
    let ents = line("A1", "TRAY", 0.0, 0.0, 1000.0, 0.0);
    // (INSUNITS code, expected um per unit)
    for (code, um) in [
        (1, Some(25_400)),
        (2, Some(304_800)),
        (4, Some(1_000)),
        (5, Some(10_000)),
        (6, Some(1_000_000)),
        (10, Some(914_400)),
        (14, Some(100_000)),
    ] {
        let p = parse_dxf(&dxf("AC1032", Some(code), &ents), "t.dxf").unwrap();
        assert_eq!(p.um_per_unit, um, "INSUNITS {code}");
        assert_eq!(p.insunits_raw, Some(code), "INSUNITS {code}");
        assert!(p.scale.is_known(), "INSUNITS {code}");
    }
}

#[test]
fn unitless_or_unsupported_units_are_never_assumed() {
    let ents = line("A1", "TRAY", 0.0, 0.0, 1000.0, 0.0);
    // 0 unitless; 3 miles, 7 km and 21 US survey foot have no exact factor
    // in this adapter; header absent entirely.
    let cases: [Option<i32>; 4] = [Some(0), Some(3), Some(7), None];
    for code in cases {
        let p = parse_dxf(&dxf("AC1032", code, &ents), "t.dxf").unwrap();
        assert_eq!(p.um_per_unit, None, "INSUNITS {code:?}");
        assert_eq!(p.scale, DrawingScale::Unknown, "INSUNITS {code:?}");
        let picks = [v("A1", 0), v("A1", 1)];
        let t = trace_route(&p, "R", &picks, TRAY).unwrap();
        assert!(
            matches!(
                &t.route.segments[0].status,
                SegmentStatus::Unresolved { .. }
            ),
            "INSUNITS {code:?}"
        );
    }
}

#[test]
fn a_pre_r2000_file_has_no_insunits_at_all() {
    let ents = line("A1", "TRAY", 0.0, 0.0, 1000.0, 0.0);
    // Even if a $INSUNITS value is present, R12 headers do not define it.
    let p = parse_dxf(&dxf("AC1009", Some(4), &ents), "r12.dxf").unwrap();
    assert_eq!(p.insunits_raw, None);
    assert_eq!(p.um_per_unit, None);
    assert_eq!(p.scale, DrawingScale::Unknown);
}

#[test]
fn header_scale_maps_exact_factors_only() {
    assert_eq!(header_scale(None), DrawingScale::Unknown);
    assert_eq!(header_scale(Some(1234)), DrawingScale::Unknown);
    assert_eq!(header_scale(Some(0)), DrawingScale::Unknown);
    assert_eq!(
        header_scale(Some(1_000)),
        DrawingScale::Units {
            unit: LinearUnit::Millimetre,
            origin: ScaleOrigin::FileHeader
        }
    );
    assert_eq!(
        header_scale(Some(25_400)),
        DrawingScale::Units {
            unit: LinearUnit::Inch,
            origin: ScaleOrigin::FileHeader
        }
    );
}

#[test]
fn a_dxf_trace_end_to_end_uses_the_declared_unit_and_the_layer_filter() {
    // Inches: a 100-unit tray line = 100 in = 2 540 000 um. A line on another
    // layer is ignored when the route layer is TRAY.
    let ents = [
        line("A1", "TRAY", 0.0, 0.0, 100.0, 0.0),
        line("A2", "WALL", 0.0, 50.0, 100.0, 50.0),
    ]
    .concat();
    let p = parse_dxf(&dxf("AC1032", Some(1), &ents), "in.dxf").unwrap();
    assert_eq!(p.paths.len(), 2);
    let t = trace_route(&p, "R", &[v("A1", 0), v("A1", 1)], &["tray"]).unwrap();
    assert_eq!(total_um(&t), 2_540_000);
    assert!(matches!(&t.route.segments[0].source, SourceRef(s) if s.contains("chemin A1")));
    // Same picks, WALL as the route layer: the tray line is not on the
    // network, but the picks are still snap points -> direct line, same 100 du.
    let w = trace_route(&p, "R", &[v("A1", 0), v("A1", 1)], &["WALL"]).unwrap();
    assert_eq!(total_um(&w), 2_540_000);
    assert!(matches!(&w.route.segments[0].source, SourceRef(s) if s.contains("ligne directe")));
}

#[test]
fn degenerate_and_unsupported_entities_never_become_paths() {
    let circle = "  0\nCIRCLE\n  5\nC1\n  8\nTRAY\n 10\n0.0\n 20\n0.0\n 30\n0.0\n 40\n5.0\n";
    let ents = [circle.to_string(), line("A1", "TRAY", 0.0, 0.0, 10.0, 0.0)].concat();
    let p = parse_dxf(&dxf("AC1032", Some(4), &ents), "t.dxf").unwrap();
    assert_eq!(p.paths.len(), 1);
    assert_eq!(p.unsupported.len(), 1);
    assert_eq!(p.unsupported[0].kind, "Circle");
    assert_eq!(p.unsupported[0].handle, "C1");
}

#[test]
fn an_empty_drawing_parses_with_a_zero_extent_and_no_snap_points() {
    let p = parse_dxf(&dxf("AC1032", Some(4), ""), "empty.dxf").unwrap();
    assert!(p.paths.is_empty() && p.equipment.is_empty());
    assert!(p.snap_points().is_empty());
    let zero = Pt { x: 0.0, y: 0.0 };
    assert_eq!(p.extents, (zero, zero));
    assert_eq!(
        trace_route(&p, "R", &["p:0,0".into(), "p:1,1".into()], TRAY)
            .unwrap()
            .route
            .segments
            .len(),
        1
    );
}

#[test]
fn garbage_bytes_are_an_error_not_a_plan() {
    assert!(matches!(
        parse_dxf(b"\x00\x01 not a drawing", "x.dxf"),
        Err(CadError::Parse(_))
    ));
}

#[test]
fn snap_points_list_equipment_first_then_vertices_with_stable_ids() {
    let plan = plan_with(
        mm_scale(),
        vec![path(
            "A",
            "TRAY",
            &[(0.0, 0.0), (1.0, 0.0)],
            &[0.0, 0.0],
            false,
        )],
        vec![block("E1", Some("T"), 0.0, 0.0)],
    );
    let ids: Vec<_> = plan.snap_points().into_iter().map(|s| s.id).collect();
    assert_eq!(ids, ["b:E1", "v:A:0", "v:A:1"]);
}
