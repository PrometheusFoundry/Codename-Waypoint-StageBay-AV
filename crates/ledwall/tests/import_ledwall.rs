//! Import of ledwalltool `.ledwall` files. The sample projects are the MIT-licensed demo files that
//! ship with ledwalltool (see docs/third-party). Expected panel, pixel and weight totals were computed
//! from the JSON itself (cols x rows - disabled, times each panel type), not from the planner.
#![cfg(feature = "import")]

use cablepath_ledwall::analysis::analyze;
use cablepath_ledwall::import::{ImportError, import_ledwall};

const SAMPLES: [(&str, &str, u64, u64, u64); 5] = [
    (
        "brompton-simple-wall",
        include_str!("fixtures/ledwalltool/brompton-simple-wall.ledwall"),
        50,
        1_548_800,
        542_500,
    ),
    (
        "novastar-simple-wall",
        include_str!("fixtures/ledwalltool/novastar-simple-wall.ledwall"),
        60,
        1_693_440,
        570_000,
    ),
    (
        "brompton-arena-show",
        include_str!("fixtures/ledwalltool/brompton-arena-show.ledwall"),
        461,
        14_715_136,
        6_070_750,
    ),
    (
        "demo-arena-set",
        include_str!("fixtures/ledwalltool/demo-arena-set.ledwall"),
        388,
        14_303_232,
        2_444_400,
    ),
    (
        "novastar-concert-stage",
        include_str!("fixtures/ledwalltool/novastar-concert-stage.ledwall"),
        578,
        18_112_512,
        5_622_600,
    ),
];

#[test]
fn every_sample_opens_with_the_files_own_totals() {
    for (name, text, panels, pixels, grams) in SAMPLES {
        let rep = import_ledwall(text).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(
            rep.unknown_models.is_empty(),
            "{name}: {:?}",
            rep.unknown_models
        );
        assert!(rep.bad_overrides.is_empty(), "{name}");
        let a = analyze(&rep.project);
        assert_eq!(a.totals.panels, panels, "{name} panels");
        assert_eq!(a.totals.pixels, pixels, "{name} pixels");
        // Panel weight plus extra per panel; rigging hardware only adds to it.
        assert!(
            a.totals.grams >= grams,
            "{name} grams {} < {grams}",
            a.totals.grams
        );
    }
}

#[test]
fn simple_wall_fields_are_converted_to_integer_units() {
    let rep = import_ledwall(SAMPLES[1].1).unwrap();
    let p = &rep.project;
    assert_eq!(p.name, "Novastar Simple Wall");
    assert_eq!(p.settings.volts, 208);
    assert_eq!(p.settings.derate_pct, 80);
    assert_eq!(p.settings.frame_rate_mhz, 60_000);
    // 500 x 500 x 88 mm panel, 8 kg.
    let s = &p.panel_types[0];
    assert_eq!(
        (s.width.um(), s.height.um(), s.depth.um(), s.grams),
        (500_000, 500_000, 88_000, 8_000)
    );
    assert_eq!(p.processors[0].spec.name, "VX400 Pro");
    assert_eq!(p.processors[0].source, Some(1));
    assert_eq!(p.walls[0].processor, Some(1));
    // The processor sits 3.5 m right, 2 m behind the wall, turned -90 degrees.
    let e = &p.equipment[0];
    assert_eq!(e.position, [3_500_000, 0, -2_000_000]);
    assert_eq!(e.yaw_mdeg, -90_000);
}

#[test]
fn sections_the_planner_does_not_model_are_listed_not_dropped() {
    let rep = import_ledwall(SAMPLES[1].1).unwrap();
    assert!(
        rep.skipped.iter().any(|s| s == "drawing"),
        "{:?}",
        rep.skipped
    );
}

#[test]
fn bad_input_is_refused_with_a_path() {
    assert!(matches!(
        import_ledwall("nope"),
        Err(ImportError::NotJson(_))
    ));
    assert_eq!(import_ledwall("[1]"), Err(ImportError::NotAProject));
    let r = import_ledwall(r#"{"panelTypes":[{"id":"a","spec":{"pxW":-3,"pxH":10}}]}"#);
    assert_eq!(r, Err(ImportError::Invalid("panelTypes[0]".into())));
    // A typed cable length that is not a usable length is reported and left out.
    let r = import_ledwall(r#"{"cableOverrides":{"d:0:0":-1,"d:0:1":6.096}}"#).unwrap();
    assert_eq!(r.bad_overrides, vec!["d:0:0".to_string()]);
    assert_eq!(r.project.cable_overrides["d:0:1"].um(), 6_096_000);
}

#[test]
fn every_shipped_example_imports_and_analyzes_without_errors() {
    use cablepath_ledwall::{analysis::analyze, examples::SAMPLES, import::import_ledwall};
    for (name, text) in SAMPLES {
        let rep = import_ledwall(text).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(!rep.project.walls.is_empty(), "{name}");
        let r = analyze(&rep.project);
        assert!(r.totals.panels > 0, "{name}");
    }
    // The headline figures upstream's own drawing set prints for the demo set.
    let demo = import_ledwall(SAMPLES[0].1).unwrap().project;
    let t = analyze(&demo).totals;
    assert_eq!(
        (t.panels, t.pixels, t.circuits, t.data_runs),
        (388, 14_303_232, 17, 27)
    );
}

#[test]
fn processor_canvas_svg_has_one_window_per_slot_and_refuses_unknown_ids() {
    use cablepath_ledwall::{analysis::analyze, import::import_ledwall, pixel_map::canvas_svg};
    let p = import_ledwall(include_str!("fixtures/ledwalltool/demo-arena-set.ledwall"))
        .unwrap()
        .project;
    let rep = analyze(&p);
    for pr in &p.processors {
        let svg = canvas_svg(&p, &rep, pr.id).expect("svg");
        let slots = rep.processors[&pr.id].slots.len();
        assert_eq!(svg.matches("<rect").count(), 1 + slots, "{}", pr.name);
    }
    assert!(canvas_svg(&p, &rep, 9999).is_none());
}
