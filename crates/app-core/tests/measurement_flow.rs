//! Revamp stage 2 (ADR-0004): unit confirmation, calibration and project
//! measurement settings, saved with the project. SYNTHETIC files only.

use cablepath_app_core::ProjectWorkspace;
use cablepath_app_dto::{MeasurementSettingsDto, WorkspaceStateDto};
use std::path::{Path, PathBuf};

const UNITLESS: &[u8] =
    include_bytes!("../../../fixtures/synthetic/dxf/synthetic-unitless-r2018.dxf");
const VENUE_MM: &[u8] =
    include_bytes!("../../../fixtures/synthetic/dxf/synthetic-venue-mm-r2018.dxf");

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-units-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn project(root: &Path, dxf: &[u8]) -> (PathBuf, ProjectWorkspace) {
    let originals = root.join("originals");
    std::fs::create_dir_all(&originals).unwrap();
    let file = originals.join("plan.dxf");
    std::fs::write(&file, dxf).unwrap();
    let path = root.join("Units.cablepath");
    let mut ws = ProjectWorkspace::create(&path).unwrap();
    ws.import_drawing(&file, true).unwrap();
    // First and last snap points: a route across the drawing.
    let snaps = ws.plan().unwrap().plan().snap_points();
    let picks = vec![snaps[0].id.clone(), snaps[snaps.len() - 1].id.clone()];
    ws.trace(&picks).unwrap();
    (path, ws)
}

fn measured(st: &WorkspaceStateDto) -> Option<i64> {
    st.cable_list.results[0].measured_path_um
}

#[test]
fn an_unitless_drawing_stays_unresolved_until_units_are_confirmed() {
    let root = tmp("confirm");
    let (path, mut ws) = project(&root, UNITLESS);
    let st = ws.state().unwrap();
    assert_eq!(measured(&st), None);
    let plan = &st.plan.as_ref().unwrap().plan;
    assert!(!plan.units_known);
    assert_eq!(plan.scale_kind, "unknown");
    // Validation (spec §12): an uncalibrated drawing is an error, and its
    // route's measurement is reported as invalid.
    let err = |st: &WorkspaceStateDto, code: &str| {
        st.validation
            .iter()
            .any(|i| i.code == code && i.severity == cablepath_app_dto::SeverityDto::Error)
    };
    assert!(err(&st, "DRAWING_UNCALIBRATED"));
    assert!(err(&st, "MEASUREMENT_INVALID"));

    let st = ws.confirm_drawing_units("mm").unwrap();
    let mm = measured(&st).expect("measured after confirming mm");
    assert_eq!(st.plan.as_ref().unwrap().plan.scale_kind, "user_confirmed");
    assert!(!err(&st, "DRAWING_UNCALIBRATED") && !err(&st, "MEASUREMENT_INVALID"));
    assert!(!st.validation.iter().any(|i| i.code == "SCALE_FROM_HEADER"));

    // Changing the confirmed unit re-measures the same picks.
    let st = ws.confirm_drawing_units("cm").unwrap();
    assert_eq!(measured(&st), Some(mm * 10));

    // Reopen: the confirmed unit and the length survive.
    drop(ws);
    let ws = ProjectWorkspace::open(&path).unwrap();
    let st = ws.state().unwrap();
    assert_eq!(measured(&st), Some(mm * 10));
    assert!(st.unrestored.is_empty());

    // Clearing goes back to "unknown": unresolved again, never guessed.
    let mut ws = ws;
    let st = ws.clear_drawing_scale().unwrap();
    assert_eq!(measured(&st), None);
}

#[test]
fn calibration_in_feet_on_a_metric_drawing_and_reopen() {
    let root = tmp("calibrate");
    let (path, mut ws) = project(&root, VENUE_MM);
    let header = measured(&ws.state().unwrap()).unwrap();
    // 3048 drawing units (mm) declared as 10 ft: the same scale as the
    // header (10 ft = 3 048 mm exactly), so the length is unchanged.
    let st = ws
        .calibrate_drawing([0.0, 0.0], [3_048.0, 0.0], "10 ft")
        .unwrap();
    assert_eq!(st.plan.as_ref().unwrap().plan.scale_kind, "calibrated");
    assert!((measured(&st).unwrap() - header).abs() <= 1);
    // Declared as 20 ft instead: twice as long.
    let st = ws
        .calibrate_drawing([0.0, 0.0], [3_048.0, 0.0], "20'")
        .unwrap();
    let doubled = measured(&st).unwrap();
    assert!((doubled - 2 * header).abs() <= 2, "{doubled} vs {header}");
    drop(ws);
    let ws = ProjectWorkspace::open(&path).unwrap();
    assert_eq!(measured(&ws.state().unwrap()), Some(doubled));
    // Back to the header scale.
    let mut ws = ws;
    let st = ws.clear_drawing_scale().unwrap();
    assert_eq!(measured(&st), Some(header));
    assert_eq!(st.plan.as_ref().unwrap().plan.scale_kind, "file_header");
}

#[test]
fn bad_calibrations_and_units_change_nothing() {
    let root = tmp("bad");
    let (_path, mut ws) = project(&root, VENUE_MM);
    let before = measured(&ws.state().unwrap());
    assert!(
        ws.calibrate_drawing([1.0, 1.0], [1.0, 1.0], "10 m")
            .is_err()
    );
    assert!(ws.calibrate_drawing([0.0, 0.0], [1.0, 0.0], "0 m").is_err());
    assert!(
        ws.calibrate_drawing([0.0, 0.0], [1.0, 0.0], "1 m 6 in")
            .is_err()
    );
    assert!(ws.confirm_drawing_units("parsec").is_err());
    assert_eq!(measured(&ws.state().unwrap()), before);
}

#[test]
fn a_bare_calibration_number_uses_the_project_input_unit() {
    let root = tmp("bare");
    let (_path, mut ws) = project(&root, VENUE_MM);
    let header = measured(&ws.state().unwrap()).unwrap();
    // Imperial project: "10" means 10 ft.
    let st = ws
        .calibrate_drawing([0.0, 0.0], [3_048.0, 0.0], "10")
        .unwrap();
    assert!((measured(&st).unwrap() - header).abs() <= 1);
}

#[test]
fn measurement_settings_are_saved_and_never_change_lengths() {
    let root = tmp("settings");
    let (path, mut ws) = project(&root, VENUE_MM);
    let before = ws.state().unwrap();
    assert_eq!(before.measurement, MeasurementSettingsDto::default());
    assert_eq!(before.measurement.system, "imperial");

    let mut dto = before.measurement.clone();
    dto.system = "metric".into();
    dto.input_unit = "m".into();
    dto.metric.decimals = 2;
    let st = ws.set_measurement(&dto).unwrap();
    assert_eq!(st.measurement, dto);
    assert_eq!(st.cable_list, before.cable_list);

    let mut bad = dto.clone();
    bad.imperial.fraction_den = 10;
    assert!(ws.set_measurement(&bad).is_err());
    let mut bad = dto.clone();
    bad.system = "cubits".into();
    assert!(ws.set_measurement(&bad).is_err());

    drop(ws);
    let ws = ProjectWorkspace::open(&path).unwrap();
    assert_eq!(ws.state().unwrap().measurement, dto);
}

#[test]
fn exports_follow_the_project_length_format() {
    let root = tmp("export-format");
    let (_path, mut ws) = project(&root, VENUE_MM);
    ws.set_export_lang(cablepath_app_dto::i18n_msg::ExportLang::Fr); // these checks read French file text
    let at = "2026-11-22T17:00:00Z";
    let csv = |ws: &ProjectWorkspace| {
        let r = ws
            .export(cablepath_app_dto::ExportFormatDto::Csv, at)
            .unwrap();
        std::fs::read_to_string(r.path).unwrap()
    };
    let imperial = csv(&ws);
    assert!(imperial.contains("Parcours mesuré (ft-in)"), "{imperial}");

    let mut dto = ws.state().unwrap().measurement;
    dto.system = "metric".into();
    dto.metric.style = "mm".into();
    dto.metric.decimals = 0;
    ws.set_measurement(&dto).unwrap();
    let metric = csv(&ws);
    assert!(metric.contains("Parcours mesuré (mm)"), "{metric}");
    // The exact µm cells are the same in both exports.
    let um = measured(&ws.state().unwrap()).unwrap().to_string();
    assert!(imperial.contains(&um) && metric.contains(&um));
    assert!(
        metric.contains(&format!(
            ",{} mm,",
            (um.parse::<i64>().unwrap() + 999) / 1000
        )),
        "{metric}"
    );
}
