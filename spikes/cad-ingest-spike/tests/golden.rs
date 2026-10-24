//! Hand-calculated expectations for the synthetic fixtures (see fixtures/synthetic/dxf/EXPECTED.md).

use std::f64::consts::PI;
use std::path::PathBuf;

use cad_ingest_spike::{inspect, span_length};

const TOL: f64 = 1e-9;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/synthetic/dxf")
        .join(name)
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < TOL
}

#[test]
fn bulge_spans() {
    // bulge 1 = semicircle; chord 4000 -> r 2000 -> pi * 2000
    assert!(close(
        span_length([0.0; 3], [4000.0, 0.0, 0.0], 1.0).0,
        PI * 2000.0
    ));
    // bulge tan(pi/8) = quarter circle; chord r*sqrt(2) -> r*pi/2. Sign only sets direction.
    let r = 1000.0;
    let b = (PI / 8.0).tan();
    let q = span_length([r, 0.0, 0.0], [0.0, r, 0.0], -b).0;
    assert!(close(q, r * PI / 2.0));
    assert!(close(span_length([0.0; 3], [3.0, 4.0, 0.0], 0.0).0, 5.0));
}

#[test]
fn millimetre_r2018_drawing() {
    let r = inspect(
        &fixture("synthetic-ballroom-mm-r2018.dxf"),
        "AV-CABLE-ROUTE",
    )
    .unwrap();
    assert_eq!(r.source.dxf_version, "R2018");
    assert_eq!(r.units.insunits_raw, Some(4));
    assert_eq!(r.units.metres_per_drawing_unit, Some(0.001));

    let tags: Vec<_> = r
        .equipment
        .iter()
        .flat_map(|e| {
            e.attributes
                .iter()
                .filter(|(t, _)| t == "TAG")
                .map(|(_, v)| v.as_str())
        })
        .collect();
    assert_eq!(tags, ["RACK-01", "SPK-01", "SPK-02"]);

    let lengths: Vec<_> = r
        .route_geometry
        .iter()
        .map(|g| g.length_m.unwrap())
        .collect();
    let expected = [20.0, 4.0 + PI * 2.0 + 6.0, 6.0];
    assert_eq!(lengths.len(), expected.len());
    for (got, want) in lengths.iter().zip(expected) {
        assert!(close(*got, want), "{got} != {want}");
    }
    assert!(r.route_geometry.iter().all(|g| !g.source.handle.is_empty()));

    // The spline is reported, not measured.
    assert_eq!(r.unsupported.len(), 1);
    assert_eq!(r.unsupported[0].entity_type, "Spline");
    assert!(
        r.findings
            .iter()
            .any(|f| f.code == "ROUTE_ENTITY_UNSUPPORTED")
    );
    assert!(!r.findings.iter().any(|f| f.code == "UNITS_UNRESOLVED"));
}

#[test]
fn r12_without_units_stays_unresolved() {
    let r = inspect(
        &fixture("synthetic-ballroom-r12-no-units.dxf"),
        "AV-CABLE-ROUTE",
    )
    .unwrap();
    assert_eq!(r.source.dxf_version, "R12");
    assert_eq!(r.units.insunits_raw, None);
    assert_eq!(r.units.status, "unresolved");
    assert_eq!(r.route_geometry.len(), 1);
    assert!(close(r.route_geometry[0].length_du, 70.0));
    assert_eq!(r.route_geometry[0].length_m, None);
    assert!(
        r.findings
            .iter()
            .any(|f| f.code == "UNITS_UNRESOLVED" && f.severity == "error")
    );
}

#[test]
fn unitless_drawing_stays_unresolved() {
    let r = inspect(&fixture("synthetic-unitless-r2018.dxf"), "AV-CABLE-ROUTE").unwrap();
    assert_eq!(r.units.insunits_raw, Some(0));
    assert!(close(r.route_geometry[0].length_du, 5.0));
    assert_eq!(r.route_geometry[0].length_m, None);
}

#[test]
fn missing_route_layer_is_flagged() {
    let r = inspect(&fixture("synthetic-ballroom-mm-r2018.dxf"), "E-CABLE").unwrap();
    assert!(r.route_geometry.is_empty());
    assert!(r.findings.iter().any(|f| f.code == "ROUTE_LAYER_MISSING"));
}

#[test]
fn edge_cases_never_become_lengths() {
    let r = inspect(&fixture("synthetic-edge-cases-r2018.dxf"), "AV-CABLE-ROUTE").unwrap();
    let measured: Vec<_> = r
        .route_geometry
        .iter()
        .map(|g| (g.entity_type, g.source.space, g.length_du, g.length_m))
        .collect();
    // 2D POLYLINE with vertex Z = 4000 measures 3000 du (Z ignored), not 5000.
    // Closed single-vertex LWPOLYLINE is zero and warned. Paper-space LINE has no metres.
    assert_eq!(
        measured,
        [
            ("POLYLINE", "model", 3000.0, Some(3.0)),
            ("LWPOLYLINE", "model", 0.0, Some(0.0)),
            ("LINE", "paper", 100.0, None),
        ]
    );
    // Polyface mesh and spline-fit polyline are unsupported; block content is reported.
    let spaces: Vec<_> = r
        .unsupported
        .iter()
        .map(|u| (u.entity_type.as_str(), u.source.space))
        .collect();
    assert_eq!(
        spaces,
        [
            ("Polyline", "model"),
            ("Polyline", "model"),
            ("LwPolyline", "block")
        ]
    );
    for code in [
        "ROUTE_ZERO_LENGTH",
        "ROUTE_IN_PAPER_SPACE",
        "ROUTE_GEOMETRY_IN_BLOCK",
    ] {
        assert!(r.findings.iter().any(|f| f.code == code), "missing {code}");
    }
}

#[test]
fn non_finite_bulge_is_not_a_length() {
    let spans =
        cad_ingest_spike::polyline_spans(&[([0.0; 3], f64::NAN), ([4.0, 0.0, 0.0], 0.0)], false);
    let inf = cad_ingest_spike::polyline_spans(
        &[([0.0; 3], f64::INFINITY), ([4.0, 0.0, 0.0], 0.0)],
        false,
    );
    assert!(!inf[0].length_du.is_finite());
    assert!(
        !spans[0].length_du.is_finite(),
        "inspect() rejects this entity as ROUTE_GEOMETRY_INVALID"
    );
}
