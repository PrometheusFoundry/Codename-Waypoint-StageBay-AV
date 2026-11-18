//! Plan import and path tracing on the SYNTHETIC venue drawing
//! (fixtures/synthetic/dxf/synthetic-venue-mm-r2018.dxf, see EXPECTED-venue.md).

use cablepath_cad::*;
use cablepath_domain::*;

const VENUE: &[u8] = include_bytes!("../../../fixtures/synthetic/dxf/synthetic-venue-mm-r2018.dxf");
const UNITLESS: &[u8] =
    include_bytes!("../../../fixtures/synthetic/dxf/synthetic-unitless-r2018.dxf");
const R12: &[u8] =
    include_bytes!("../../../fixtures/synthetic/dxf/synthetic-ballroom-r12-no-units.dxf");

const TRAY: &[&str] = &["AV-TRAY"];

fn venue() -> Plan {
    parse_dxf(VENUE, "synthetic-venue-mm-r2018.dxf").unwrap()
}

fn block(plan: &Plan, tag: &str) -> String {
    plan.equipment
        .iter()
        .find(|b| b.tag.as_deref() == Some(tag))
        .unwrap_or_else(|| panic!("{tag}"))
        .snap_id()
}

/// Snap id of the tray vertex at (x, y) mm.
fn tray(plan: &Plan, x: f64, y: f64) -> String {
    plan.snap_points()
        .into_iter()
        .find(|s| s.layer == "AV-TRAY" && s.at == Pt { x, y })
        .unwrap_or_else(|| panic!("tray vertex at {x},{y}"))
        .id
}

#[test]
fn venue_plan_has_units_layers_equipment_and_tray() {
    let p = venue();
    assert_eq!(p.um_per_unit, Some(1000), "millimetres");
    assert_eq!(p.insunits_raw, Some(4));
    assert_eq!(p.dxf_version, "R2018");
    for l in ["A-WALL", "A-STAGE", "AV-EQUIP", "AV-TRAY"] {
        assert!(p.layers.iter().any(|x| x == l), "{l}");
    }
    let mut tags: Vec<_> = p.equipment.iter().filter_map(|b| b.tag.clone()).collect();
    tags.sort();
    assert_eq!(tags, ["PJ-01", "RACK-01", "SPK-L", "SPK-R"]);
    assert_eq!(p.paths.iter().filter(|x| x.layer == "AV-TRAY").count(), 3);
    assert_eq!(
        p.extents,
        (
            Pt { x: 0.0, y: 0.0 },
            Pt {
                x: 30000.0,
                y: 20000.0
            }
        )
    );
    assert!(p.texts.iter().any(|t| t.text == "SCENE"));
}

#[test]
fn tracing_along_the_tray_follows_its_vertices() {
    let p = venue();
    // RACK-01 -> down to the tray -> west wall -> SPK-L: picks on the same
    // polyline are measured along it: 1500 + 14500 + 16500 + 7500 = 40 000 mm.
    let picks = [
        block(&p, "RACK-01"),
        tray(&p, 8000.0, 17000.0),
        block(&p, "SPK-L"),
    ];
    let t = trace_route(&p, "C-001", &picks, TRAY).unwrap();
    assert_eq!(t.route.id, "C-001");
    assert_eq!(t.label, "RACK-01 \u{2192} SPK-L");
    assert_eq!(t.from_tag.as_deref(), Some("RACK-01"));
    assert_eq!(t.to_tag.as_deref(), Some("SPK-L"));
    let total: i64 = t
        .route
        .segments
        .iter()
        .map(|s| match &s.status {
            SegmentStatus::Measured(l) => l.um(),
            other => panic!("{other:?}"),
        })
        .sum();
    assert_eq!(total, 40_000_000);
    // Each leg says where it came from.
    assert!(
        t.route.segments[0]
            .source
            .0
            .starts_with("synthetic-venue-mm-r2018.dxf#")
    );
    assert!(t.route.segments[0].source.0.contains("chemin"));
}

#[test]
fn picks_on_one_tray_line_follow_it() {
    let p = venue();
    // RACK-01 (15000,2000) to PJ-01 (15000,9000) along the ceiling drop line.
    let t = trace_route(
        &p,
        "C-002",
        &[block(&p, "RACK-01"), block(&p, "PJ-01")],
        TRAY,
    )
    .unwrap();
    assert_eq!(t.route.segments.len(), 1);
    assert_eq!(
        t.route.segments[0].status,
        SegmentStatus::Measured(Length::from_um(7_000_000))
    );
    assert!(t.route.segments[0].source.0.contains("chemin"));
}

#[test]
fn a_leg_off_the_network_is_a_rounded_direct_line() {
    let p = venue();
    // SPK-L (8000,17000) to the stage corner (9000,16000), which is not on a
    // tray: sqrt(1000^2 + 1000^2) = 1414.2135623... mm -> 1 414 214 um.
    let corner = p
        .snap_points()
        .into_iter()
        .find(|s| {
            s.layer == "A-STAGE"
                && s.at
                    == Pt {
                        x: 9000.0,
                        y: 16000.0,
                    }
        })
        .unwrap()
        .id;
    let t = trace_route(&p, "C-003", &[block(&p, "SPK-L"), corner], TRAY).unwrap();
    assert_eq!(
        t.route.segments[0].status,
        SegmentStatus::Measured(Length::from_um(1_414_214))
    );
    assert!(t.route.segments[0].source.0.contains("ligne directe"));
}

#[test]
fn walls_are_not_cable_paths() {
    let p = venue();
    // Without a route layer nothing is followed: RACK-01 to SPK-L is direct.
    let t = trace_route(&p, "C-5", &[block(&p, "RACK-01"), block(&p, "SPK-L")], &[]).unwrap();
    assert!(t.route.segments[0].source.0.contains("ligne directe"));
}

#[test]
fn unknown_units_keep_every_leg_unresolved() {
    for (bytes, name) in [(UNITLESS, "unitless.dxf"), (R12, "r12.dxf")] {
        let p = parse_dxf(bytes, name).unwrap();
        assert_eq!(p.um_per_unit, None, "{name}");
        let snaps = p.snap_points();
        let picks = [snaps[0].id.clone(), snaps[snaps.len() - 1].id.clone()];
        let t = trace_route(&p, "C-9", &picks, TRAY).unwrap();
        assert!(!t.route.segments.is_empty());
        for s in &t.route.segments {
            assert!(
                matches!(&s.status, SegmentStatus::Unresolved { reason } if reason.contains("unit")),
                "{name}: {:?}",
                s.status
            );
        }
    }
}

#[test]
fn bad_picks_are_refused() {
    let p = venue();
    assert_eq!(
        trace_route(&p, "C-1", &[block(&p, "RACK-01")], TRAY),
        Err(CadError::TooFewPoints)
    );
    assert_eq!(
        trace_route(&p, "C-1", &[block(&p, "RACK-01"), "nope".into()], TRAY),
        Err(CadError::UnknownSnapPoint("nope".into()))
    );
}

#[test]
fn garbage_is_an_error_not_a_plan() {
    assert!(matches!(
        parse_dxf(b"not a drawing", "x.dxf"),
        Err(CadError::Parse(_))
    ));
}

#[test]
fn the_drawn_polyline_walks_the_tray_vertices() {
    let p = venue();
    let picks = [
        block(&p, "RACK-01"),
        tray(&p, 8000.0, 17000.0),
        block(&p, "SPK-L"),
    ];
    let t = trace_route(&p, "C-001", &picks, TRAY).unwrap();
    let xy: Vec<(f64, f64)> = t.polyline.iter().map(|q| (q.x, q.y)).collect();
    assert_eq!(
        xy,
        [
            (15000.0, 2000.0),
            (15000.0, 500.0),
            (500.0, 500.0),
            (500.0, 17000.0),
            (8000.0, 17000.0)
        ]
    );
}

#[test]
fn the_display_plan_carries_no_lengths_and_names_the_units() {
    let d = plan_dto(&venue());
    assert_eq!(d.units_label, "mm (INSUNITS 4)");
    assert!(d.units_known);
    assert_eq!(d.extents, [0.0, 0.0, 30000.0, 20000.0]);
    assert_eq!(d.equipment.len(), 4);
    assert!(d.snaps.iter().any(|s| s.tag.as_deref() == Some("SPK-R")));
    let r12 = plan_dto(&parse_dxf(R12, "r12.dxf").unwrap());
    assert!(!r12.units_known);
    assert!(r12.units_label.starts_with("inconnues"));
}

#[test]
fn two_picks_follow_the_tray_network_across_joined_runs() {
    let p = venue();
    // RACK-01 to SPK-R: west run down to (15000,500), then the east run
    // that starts there: 1500 + 14500 + 16500 + 7500 = 40 000 mm.
    let t = trace_route(
        &p,
        "C-004",
        &[block(&p, "RACK-01"), block(&p, "SPK-R")],
        TRAY,
    )
    .unwrap();
    assert_eq!(t.label, "RACK-01 \u{2192} SPK-R");
    assert_eq!(t.route.segments.len(), 1);
    assert_eq!(
        t.route.segments[0].status,
        SegmentStatus::Measured(Length::from_um(40_000_000))
    );
    assert!(
        t.route.segments[0].source.0.contains(" + "),
        "{}",
        t.route.segments[0].source.0
    );
    assert_eq!(t.polyline.len(), 5);
}
