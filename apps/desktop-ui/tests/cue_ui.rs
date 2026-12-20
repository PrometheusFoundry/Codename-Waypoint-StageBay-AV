//! Show Control cues page helpers: pure list editing and running a GO against
//! the engine and the lights. No clock, no window.

use cablepath_app_dto::{CueListDto, FixtureDto};
use cablepath_desktop_ui::cue_ui::*;
use cablepath_showctl::{Engine, Lights};

fn fx() -> FixtureDto {
    FixtureDto {
        id: "fx1".into(),
        name: "Front Wash".into(),
        protocol: "sacn".into(),
        universe: 1,
        address: 1,
        attrs: vec!["Red".into(), "Green".into(), "Blue".into()],
        ..FixtureDto::default()
    }
}

#[test]
fn new_cues_get_fresh_ids_and_safe_defaults() {
    let mut l = CueListDto::default();
    let a = new_cue(&l, "memo");
    assert_eq!(
        (a.id, a.number.as_str(), a.cont.as_str(), a.armed),
        (1, "1", "none", true)
    );
    l.cues.push(a);
    let b = new_cue(&l, "light");
    assert_eq!((b.id, b.protocol.as_str(), b.universe), (2, "sacn", 1));
    l.cues.remove(0);
    assert_eq!(next_cue_id(&l), 1, "an empty list starts again at 1");
}

#[test]
fn moving_a_cue_stays_inside_the_list() {
    let mut l = CueListDto::default();
    for _ in 0..3 {
        let c = new_cue(&l, "memo");
        l.cues.push(c);
    }
    assert!(!move_cue(&mut l, 0, -1));
    assert!(!move_cue(&mut l, 2, 1));
    assert!(!move_cue(&mut l, 9, -1));
    assert!(move_cue(&mut l, 0, 1));
    assert_eq!(
        l.cues.iter().map(|c| c.id).collect::<Vec<_>>(),
        vec![2, 1, 3]
    );
}

#[test]
fn attributes_are_split_and_trimmed() {
    assert_eq!(
        parse_attrs(" Red, Green ,, Blue "),
        vec!["Red", "Green", "Blue"]
    );
    assert!(parse_attrs(" , ").is_empty());
}

#[test]
fn go_runs_a_light_cue_into_the_lights_and_the_dashboard() {
    let mut l = CueListDto {
        fixtures: vec![fx()],
        ..CueListDto::default()
    };
    let mut c = new_cue(&l, "light");
    c.channels = "\"Front Wash\".Green=full".into();
    c.fade_ms = 1000;
    l.cues.push(c);
    let mut engine = Engine::new(engine_cues(&l).unwrap());
    let mut lights = Lights::new();
    let patch = patch(&l);
    for f in engine.go(0) {
        apply_fired(&mut lights, &f, &patch).unwrap();
    }
    lights.tick(500);
    let rows = dashboard_rows(&lights);
    assert_eq!(rows[0].0, "sACN 1");
    assert_eq!(
        rows[0].1,
        vec![0, 128],
        "half way through the fade, green only"
    );
    assert!(rows[0].2, "fading");
    lights.tick(1000);
    assert_eq!(dashboard_rows(&lights)[0].1, vec![0, 255]);
}

#[test]
fn a_bad_channel_text_is_refused_with_the_reason() {
    let mut l = CueListDto {
        fixtures: vec![fx()],
        ..CueListDto::default()
    };
    let mut c = new_cue(&l, "light");
    c.channels = "Nope=full".into();
    l.cues.push(c);
    let mut engine = Engine::new(engine_cues(&l).unwrap());
    let mut lights = Lights::new();
    let f = engine.go(0);
    let e = apply_fired(&mut lights, &f[0], &patch(&l)).unwrap_err();
    assert!(e.contains("Nope"), "{e}");
    assert!(dashboard_rows(&lights).is_empty(), "nothing was sent");
}
