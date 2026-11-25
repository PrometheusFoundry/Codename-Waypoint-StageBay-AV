//! Migration 6: measurement settings and per-drawing scale (ADR-0004).
//! Synthetic data only.

use cablepath_domain::measure::*;
use cablepath_domain::{Length, LinearUnit};
use cablepath_project_store::*;
use std::path::PathBuf;

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-meas-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A project with one registered (synthetic) drawing; returns its source id.
fn project_with_drawing(name: &str) -> (PathBuf, ProjectStore, String) {
    let dir = tmp(name);
    let original = dir.join("plan.dxf");
    std::fs::write(&original, b"0\nEOF\n").unwrap();
    let project = dir.join("p.cablepath");
    let mut store = ProjectStore::create(&project).unwrap();
    let reg = store
        .register_source(&original, SourcePolicy::Copy)
        .unwrap();
    (project, store, reg.source.id)
}

#[test]
fn a_new_project_defaults_to_imperial_feet_inches() {
    let (_p, store, _) = project_with_drawing("defaults");
    assert_eq!(
        store.load_measurement().unwrap(),
        MeasurementSettings::IMPERIAL
    );
}

#[test]
fn settings_round_trip_and_survive_reopen() {
    let (p, mut store, _) = project_with_drawing("settings");
    let mut s = MeasurementSettings::METRIC;
    s.metric = s.metric.with_decimals(2).with_rounding(Rounding::Nearest);
    s.imperial = LengthFormat::FEET_INCHES_16
        .with_style(LengthStyle::FeetDecimalInches)
        .with_decimals(1)
        .with_fraction(32)
        .with_notation(ImperialNotation::Words);
    s.drawing_unit_hint = LinearUnit::Inch;
    store.save_measurement(&s).unwrap();
    drop(store);
    let store = ProjectStore::open(&p).unwrap();
    assert_eq!(store.load_measurement().unwrap(), s);
}

#[test]
fn invalid_settings_are_refused_and_nothing_changes() {
    let (_p, mut store, _) = project_with_drawing("invalid");
    let mut s = MeasurementSettings::IMPERIAL;
    s.imperial = s.imperial.with_fraction(10);
    assert!(matches!(
        store.save_measurement(&s),
        Err(StoreError::Corrupt(_))
    ));
    let mut s = MeasurementSettings::IMPERIAL;
    s.metric = s.metric.with_style(LengthStyle::DecimalFeet);
    assert!(store.save_measurement(&s).is_err());
    assert_eq!(
        store.load_measurement().unwrap(),
        MeasurementSettings::IMPERIAL
    );
}

#[test]
fn drawing_scales_round_trip_exactly_with_history() {
    let (p, mut store, id) = project_with_drawing("scale");
    assert_eq!(store.drawing_scale(&id).unwrap(), None);

    let confirmed = DrawingScale::Units {
        unit: LinearUnit::Inch,
        origin: ScaleOrigin::UserConfirmed,
    };
    store.set_drawing_scale(&id, Some(&confirmed)).unwrap();
    assert_eq!(store.drawing_scale(&id).unwrap(), Some(confirmed));

    let known = parse_length("20' 6 1/2\"", None).unwrap();
    let cal = DrawingScale::Calibrated(
        Calibration::from_points((1.25, -3.5), (247.125, 0.0625), &known).unwrap(),
    );
    store.set_drawing_scale(&id, Some(&cal)).unwrap();
    drop(store);
    let mut store = ProjectStore::open(&p).unwrap();
    let back = store.drawing_scale(&id).unwrap().unwrap();
    assert_eq!(back, cal);
    // The same measurement after the round trip, to the micrometre.
    assert_eq!(
        back.measure(123.456).unwrap(),
        cal.measure(123.456).unwrap()
    );
    match &back {
        DrawingScale::Calibrated(c) => {
            assert_eq!(c.entered, "20' 6 1/2\"");
            assert_eq!(c.known, Length::from_um(6_261_100));
        }
        other => panic!("{other:?}"),
    }

    store.set_drawing_scale(&id, None).unwrap();
    assert_eq!(store.drawing_scale(&id).unwrap(), None);
    assert_eq!(store.drawing_scale_history_len().unwrap(), 3);
}

#[test]
fn header_and_unknown_scales_are_not_saved_as_choices() {
    let (_p, mut store, id) = project_with_drawing("header");
    let header = DrawingScale::Units {
        unit: LinearUnit::Millimetre,
        origin: ScaleOrigin::FileHeader,
    };
    assert!(store.set_drawing_scale(&id, Some(&header)).is_err());
    assert!(
        store
            .set_drawing_scale(&id, Some(&DrawingScale::Unknown))
            .is_err()
    );
    assert_eq!(store.drawing_scale_history_len().unwrap(), 0);
}

#[test]
fn an_unregistered_drawing_cannot_get_a_scale() {
    let (_p, mut store, _) = project_with_drawing("unknown");
    let s = DrawingScale::Units {
        unit: LinearUnit::Foot,
        origin: ScaleOrigin::UserConfirmed,
    };
    assert!(matches!(
        store.set_drawing_scale("SRC-NOPE", Some(&s)),
        Err(StoreError::UnknownSource(_))
    ));
}

#[test]
fn scale_history_is_append_only() {
    let (p, mut store, id) = project_with_drawing("append");
    let s = DrawingScale::Units {
        unit: LinearUnit::Foot,
        origin: ScaleOrigin::UserConfirmed,
    };
    store.set_drawing_scale(&id, Some(&s)).unwrap();
    drop(store);
    let conn = rusqlite::Connection::open(p.join("data").join("project.sqlite")).unwrap();
    assert!(
        conn.execute("UPDATE drawing_scale_history SET unit = 'm'", [])
            .is_err()
    );
    assert!(
        conn.execute("DELETE FROM drawing_scale_history", [])
            .is_err()
    );
}

#[test]
fn a_version_5_project_migrates_to_imperial_defaults() {
    let dir = tmp("v5");
    let project = dir.join("old.cablepath");
    let data = project.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let conn = rusqlite::Connection::open(data.join("project.sqlite")).unwrap();
    conn.execute_batch(
        "CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, name TEXT NOT NULL,
         applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP) STRICT;",
    )
    .unwrap();
    for v in 1..=5 {
        conn.execute_batch(migration_sql(v).unwrap()).unwrap();
        conn.execute(
            "INSERT INTO schema_migrations (version, name) VALUES (?1, 'old')",
            [v],
        )
        .unwrap();
    }
    conn.pragma_update(None, "application_id", APPLICATION_ID)
        .unwrap();
    drop(conn);

    let store = ProjectStore::open(&project).unwrap();
    assert_eq!(store.schema_version().unwrap(), LATEST_SCHEMA_VERSION);
    assert_eq!(
        store.load_measurement().unwrap(),
        MeasurementSettings::IMPERIAL
    );
    // The v5 file was backed up before migrating.
    let backups = std::fs::read_dir(&data)
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains("v5")
        })
        .count();
    assert!(backups >= 1, "backup of v5 expected");
}
