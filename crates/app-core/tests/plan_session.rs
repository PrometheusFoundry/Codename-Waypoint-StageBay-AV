//! Desktop plan session on the SYNTHETIC venue drawing: open, trace, totals
//! from the engine, and path checks for a DXF opened from disk.

use cablepath_app_core::{AppError, PlanSession, ProjectSource};
use std::path::PathBuf;

fn block(s: &PlanSession, tag: &str) -> String {
    s.plan()
        .equipment
        .iter()
        .find(|b| b.tag.as_deref() == Some(tag))
        .unwrap_or_else(|| panic!("{tag}"))
        .snap_id()
}

#[test]
fn demo_plan_traces_three_routes_with_engine_totals() {
    let mut s = PlanSession::demo().unwrap();
    assert!(s.state().unwrap().snapshot.routes.is_empty());
    for to in ["SPK-L", "SPK-R", "PJ-01"] {
        let picks = vec![block(&s, "RACK-01"), block(&s, to)];
        s.trace(&picks).unwrap();
    }
    let st = s.state().unwrap();
    let ids: Vec<_> = st
        .snapshot
        .routes
        .iter()
        .map(|r| r.route_id.as_str())
        .collect();
    assert_eq!(ids, ["C-001", "C-002", "C-003"]);
    assert!(st.synthetic);
    assert!(st.snapshot.routes.iter().all(|r| r.synthetic));
    assert_eq!(
        st.snapshot.routes[0].label,
        "SYNTHETIC: RACK-01 \u{2192} SPK-L"
    );
    // The end tags travel with the summaries (De / A columns of the takeoff).
    let ends: Vec<_> = st
        .snapshot
        .routes
        .iter()
        .map(|r| (r.from.as_deref(), r.to.as_deref()))
        .collect();
    assert_eq!(
        ends,
        [
            (Some("RACK-01"), Some("SPK-L")),
            (Some("RACK-01"), Some("SPK-R")),
            (Some("RACK-01"), Some("PJ-01")),
        ]
    );
    // Millimetre drawing: 1 000 um per unit, for the scale bar.
    assert_eq!(st.plan.um_per_unit, Some(1_000));
    assert_eq!(st.snapshot.summary.resolved_count, 3);
    assert_eq!(
        st.snapshot.summary.total_required_resolved_um,
        Some(87_000_000)
    );
    assert_eq!(st.traced.len(), 3);
    assert_eq!(st.route_layers, ["AV-TRAY"]);
    assert_eq!(
        s.calculate_route("C-003").unwrap().required_length_um,
        Some(7_000_000)
    );
    s.undo_last();
    assert_eq!(s.state().unwrap().snapshot.routes.len(), 2);
}

#[test]
fn failed_trace_adds_nothing() {
    let mut s = PlanSession::demo().unwrap();
    let one = vec![block(&s, "RACK-01")];
    assert!(matches!(s.trace(&one), Err(AppError::Plan(_))));
    let unknown = vec![block(&s, "RACK-01"), "b:NOPE".to_string()];
    assert!(matches!(s.trace(&unknown), Err(AppError::Plan(_))));
    assert!(s.traced().is_empty());
}

#[test]
fn open_dxf_reads_the_file_and_is_not_synthetic() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/synthetic/dxf/synthetic-venue-mm-r2018.dxf")
        .canonicalize()
        .unwrap();
    let mut s = PlanSession::open_dxf(&path).unwrap();
    assert_eq!(s.plan().file_name, "synthetic-venue-mm-r2018.dxf");
    let picks = vec![block(&s, "RACK-01"), block(&s, "PJ-01")];
    s.trace(&picks).unwrap();
    let st = s.state().unwrap();
    assert!(!st.synthetic);
    assert!(!st.snapshot.routes[0].synthetic);
    assert_eq!(st.snapshot.routes[0].label, "RACK-01 \u{2192} PJ-01");
}

#[test]
fn open_dxf_refuses_relative_wrong_extension_and_missing() {
    for p in [
        "venue.dxf",
        "/tmp/not-a-drawing.txt",
        "/nonexistent/cablepath/plan.dxf",
    ] {
        let e = PlanSession::open_dxf(std::path::Path::new(p));
        assert!(matches!(e, Err(AppError::Plan(_))), "{p}");
    }
}
