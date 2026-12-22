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

/// Sum of measured legs, or `None` when any leg is unresolved.
fn measured_total(t: &TracedRoute) -> Option<i64> {
    t.route
        .segments
        .iter()
        .map(|s| match &s.status {
            SegmentStatus::Measured(l) => Some(l.um()),
            SegmentStatus::Unresolved { .. } => None,
        })
        .sum()
}

#[test]
fn header_units_become_the_starting_scale() {
    let p = venue();
    assert_eq!(
        p.scale,
        DrawingScale::Units {
            unit: LinearUnit::Millimetre,
            origin: ScaleOrigin::FileHeader
        }
    );
    let d = plan_dto(&p);
    assert_eq!(d.scale_kind, "file_header");
    assert_eq!(d.scale_um_per_unit, Some(1_000.0));
    for (bytes, name) in [(UNITLESS, "unitless.dxf"), (R12, "r12.dxf")] {
        let p = parse_dxf(bytes, name).unwrap();
        assert_eq!(p.scale, DrawingScale::Unknown, "{name}");
        let d = plan_dto(&p);
        assert!(!d.units_known);
        assert_eq!(d.scale_kind, "unknown");
        assert_eq!(d.scale_um_per_unit, None);
    }
}

#[test]
fn a_confirmed_unit_measures_an_unitless_drawing() {
    let mut p = parse_dxf(UNITLESS, "unitless.dxf").unwrap();
    let snaps = p.snap_points();
    let picks = [snaps[0].id.clone(), snaps[snaps.len() - 1].id.clone()];
    assert_eq!(
        measured_total(&trace_route(&p, "C-1", &picks, TRAY).unwrap()),
        None
    );

    p.scale = DrawingScale::Units {
        unit: LinearUnit::Millimetre,
        origin: ScaleOrigin::UserConfirmed,
    };
    let mm = measured_total(&trace_route(&p, "C-1", &picks, TRAY).unwrap()).unwrap();
    assert!(mm > 0);
    let d = plan_dto(&p);
    assert!(d.units_known);
    assert_eq!(d.scale_kind, "user_confirmed");
    assert!(
        d.units_label.starts_with("mm (confirmé"),
        "{}",
        d.units_label
    );

    // The same geometry confirmed in inches is exactly 25.4 times longer
    // (up to one micrometre of rounding per leg).
    p.scale = DrawingScale::Units {
        unit: LinearUnit::Inch,
        origin: ScaleOrigin::UserConfirmed,
    };
    let t = trace_route(&p, "C-1", &picks, TRAY).unwrap();
    let inches = measured_total(&t).unwrap();
    let legs = t.route.segments.len() as i64;
    assert!(
        (inches - mm * 254 / 10).abs() <= 26 * legs,
        "{inches} vs {mm}"
    );
}

#[test]
fn a_calibration_replaces_the_header_scale() {
    let mut p = venue();
    let picks = [block(&p, "RACK-01"), block(&p, "SPK-L")];
    let header = measured_total(&trace_route(&p, "C-1", &picks, &[]).unwrap()).unwrap();
    // Calibrate as if 1 000 drawing units were 1 m: same as the mm header.
    let one_m = parse_length("1 m", None).unwrap();
    p.scale = DrawingScale::Calibrated(
        Calibration::from_points((0.0, 0.0), (1_000.0, 0.0), &one_m).unwrap(),
    );
    assert_eq!(
        measured_total(&trace_route(&p, "C-1", &picks, &[]).unwrap()),
        Some(header)
    );
    // Calibrate 1 000 units = 2 m: every length doubles.
    let two_m = parse_length("2 m", None).unwrap();
    p.scale = DrawingScale::Calibrated(
        Calibration::from_points((0.0, 0.0), (1_000.0, 0.0), &two_m).unwrap(),
    );
    let doubled = measured_total(&trace_route(&p, "C-1", &picks, &[]).unwrap()).unwrap();
    assert!((doubled - 2 * header).abs() <= 1, "{doubled} vs {header}");
    let d = plan_dto(&p);
    assert_eq!(d.scale_kind, "calibrated");
    assert!(d.units_label.contains("étalonné"), "{}", d.units_label);
    assert_eq!(d.scale_um_per_unit, Some(2_000.0));
}

#[test]
fn annotate_dxf_adds_routes_on_their_own_layer_and_keeps_the_drawing() {
    let before = parse_dxf(VENUE, "b.dxf").unwrap();
    let notes = [Annotation {
        polyline: vec![Pt { x: 0.0, y: 0.0 }, Pt { x: 4000.0, y: 0.0 }],
        label: "C-001 XLR3 12 ft".into(),
        department: None,
    }];
    let out = annotate_dxf(VENUE, &notes, 50.0).unwrap();
    let after = parse_dxf(&out, "b-annotated.dxf").unwrap();
    // Original entities are all still there, unchanged.
    for p in &before.paths {
        assert!(
            after
                .paths
                .iter()
                .any(|q| q.layer == p.layer && q.points == p.points)
        );
    }
    assert_eq!(after.equipment.len(), before.equipment.len());
    // One new path and one text, on the annotation layer only.
    assert_eq!(after.paths.len(), before.paths.len() + 1);
    assert_eq!(after.texts.len(), before.texts.len() + 1);
    let new_path = after
        .paths
        .iter()
        .find(|p| p.layer == ANNOTATION_LAYER)
        .expect("annotation path");
    assert_eq!(
        new_path.points,
        vec![Pt { x: 0.0, y: 0.0 }, Pt { x: 4000.0, y: 0.0 }]
    );
    let t = after
        .texts
        .iter()
        .find(|t| t.layer == ANNOTATION_LAYER)
        .unwrap();
    assert_eq!(t.text, "C-001 XLR3 12 ft");
    assert_eq!(t.at, Pt { x: 2000.0, y: 0.0 });
    assert!(after.layers.iter().any(|l| l == ANNOTATION_LAYER));
}

#[test]
fn annotate_dxf_refuses_a_short_path_and_bad_bytes() {
    let short = [Annotation {
        polyline: vec![Pt { x: 0.0, y: 0.0 }],
        label: "x".into(),
        department: None,
    }];
    assert_eq!(
        annotate_dxf(VENUE, &short, 1.0),
        Err(CadError::TooFewPoints)
    );
    assert!(matches!(
        annotate_dxf(b"not a dxf", &[], 1.0),
        Err(CadError::Parse(_))
    ));
}

// --- DWG spike (acadrust) -------------------------------------------------
// SYNTHETIC: the DWG is written by acadrust itself from the synthetic venue
// DXF. That proves our adapter and the DXF re-parse, not that acadrust reads
// DWGs saved by AutoCAD (NOT RUN: needs an authorised real DWG).

fn synthetic_dwg() -> Vec<u8> {
    let doc = acadrust::DxfReader::from_reader(std::io::Cursor::new(VENUE.to_vec()))
        .unwrap()
        .read()
        .unwrap();
    acadrust::DwgWriter::write_to_vec(&doc).unwrap()
}

#[test]
fn a_dwg_gives_the_same_plan_as_its_dxf() {
    let dwg = synthetic_dwg();
    assert!(dwg::is_dwg(&dwg) && !dwg::is_dwg(VENUE));
    let from_dxf = parse_dxf(VENUE, "v.dxf").unwrap();
    let from_dwg = parse_drawing(&dwg, "v.dwg").unwrap();
    assert_eq!(from_dwg.paths.len(), from_dxf.paths.len());
    assert_eq!(from_dwg.equipment.len(), from_dxf.equipment.len());
    for b in &from_dxf.equipment {
        assert!(
            from_dwg
                .equipment
                .iter()
                .any(|d| d.tag == b.tag && d.at == b.at),
            "{:?}",
            b.tag
        );
    }
    for p in &from_dxf.paths {
        assert!(from_dwg.paths.iter().any(|q| q.points == p.points));
    }
    assert_eq!(from_dwg.um_per_unit, from_dxf.um_per_unit);
}

#[test]
fn the_conversion_reports_what_it_read() {
    let (dxf, rep) = dwg::dwg_to_dxf(&synthetic_dwg()).unwrap();
    assert!(rep.version.starts_with("AC10"));
    assert!(!rep.entities.is_empty());
    println!("{rep:?}");
    assert!(parse_dxf(&dxf, "x").is_ok());
    assert!(matches!(dwg::dwg_to_dxf(VENUE), Err(CadError::Parse(_))));
    assert!(matches!(
        dwg::dwg_to_dxf(b"AC1032 truncated"),
        Err(CadError::Parse(_))
    ));
}

#[test]
fn annotate_dxf_puts_each_department_on_its_own_layer() {
    let notes = [
        Annotation {
            polyline: vec![Pt { x: 0.0, y: 0.0 }, Pt { x: 4000.0, y: 0.0 }],
            label: "C-001".into(),
            department: Some(("audio".into(), 1)),
        },
        Annotation {
            polyline: vec![
                Pt { x: 0.0, y: 100.0 },
                Pt {
                    x: 4000.0,
                    y: 100.0,
                },
            ],
            label: "C-002".into(),
            department: Some(("video".into(), 5)),
        },
        Annotation {
            polyline: vec![
                Pt { x: 0.0, y: 200.0 },
                Pt {
                    x: 4000.0,
                    y: 200.0,
                },
            ],
            label: "C-003".into(),
            department: None,
        },
    ];
    let out = annotate_dxf(VENUE, &notes, 50.0).unwrap();
    let after = parse_dxf(&out, "d.dxf").unwrap();
    for layer in ["STAGEBAY-AUDIO", "STAGEBAY-VIDEO", ANNOTATION_LAYER] {
        assert!(after.layers.iter().any(|l| l == layer), "{layer}");
        assert_eq!(after.paths.iter().filter(|p| p.layer == layer).count(), 1);
    }
}
