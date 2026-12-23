//! Show control (ADR-0009): the cue list and lighting patch save whole, feed
//! Live Mode's run of show, report problems, and drive the `showctl` engine.
//! Synthetic data only.

use cablepath_app_core::{ProjectWorkspace, showcontrol};
use cablepath_app_dto::{CueDto, CueListDto, FixtureDto, ShowCueDto, ShowDto};
use std::path::PathBuf;

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-sc-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn memo(id: i64, name: &str, ms: i64) -> CueDto {
    CueDto {
        id,
        name: name.into(),
        kind: "memo".into(),
        duration_ms: ms,
        cont: "none".into(),
        armed: true,
        ..CueDto::default()
    }
}

fn light(id: i64, channels: &str, fade_ms: i64) -> CueDto {
    CueDto {
        id,
        name: "Wash".into(),
        kind: "light".into(),
        cont: "follow".into(),
        armed: true,
        protocol: "sacn".into(),
        universe: 1,
        channels: channels.into(),
        fade_ms,
        ..CueDto::default()
    }
}

fn fx() -> FixtureDto {
    FixtureDto {
        id: "f1".into(),
        name: "Front Wash".into(),
        protocol: "sacn".into(),
        universe: 1,
        address: 1,
        attrs: vec!["Red".into(), "Green".into(), "Blue".into()],
        // Group and plot position travel with the patch through save and reopen.
        group: "Front".into(),
        plot_x_mm: Some(-1500),
        plot_y_mm: Some(2500),
        ..FixtureDto::default()
    }
}

#[test]
fn cue_list_saves_whole_feeds_live_mode_and_reopens() {
    let root = tmp("a");
    let project = root.join("S.cablepath");
    let mut ws = ProjectWorkspace::create(&project).unwrap();
    let list = CueListDto {
        cues: vec![
            memo(1, "Doors", 60_000),
            light(2, "\"Front Wash\"=full", 2000),
        ],
        fixtures: vec![fx()],
        start_ms: Some(32_400_000),
        ..CueListDto::default()
    };
    let st = ws.set_cue_list(&list).unwrap();
    assert_eq!(st.cue_list, list);
    assert!(st.cue_problems.is_empty(), "{:?}", st.cue_problems);
    // Live Mode reads the same list: a light lasts its fade.
    assert_eq!(
        st.show,
        ShowDto {
            cues: vec![
                ShowCueDto {
                    name: "Doors".into(),
                    duration_ms: 60_000
                },
                ShowCueDto {
                    name: "Wash".into(),
                    duration_ms: 2000
                }
            ]
        }
    );
    drop(ws);
    let ws = ProjectWorkspace::open(&project).unwrap();
    assert_eq!(ws.state().unwrap().cue_list, list);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn old_run_of_show_editor_cannot_flatten_show_control_cues() {
    let root = tmp("b");
    let mut ws = ProjectWorkspace::create(&root.join("S.cablepath")).unwrap();
    let list = CueListDto {
        cues: vec![memo(1, "A", 1000), light(2, "1=full", 500)],
        fixtures: vec![fx()],
        ..CueListDto::default()
    };
    ws.set_cue_list(&list).unwrap();
    let e = ws
        .set_show(&ShowDto {
            cues: vec![ShowCueDto {
                name: "X".into(),
                duration_ms: 1,
            }],
        })
        .unwrap_err();
    assert!(e.to_string().contains("Show Control"), "{e}");
    assert_eq!(ws.state().unwrap().cue_list, list, "nothing changed");
    // Memo-only lists stay editable from the old card and keep the patch.
    ws.set_cue_list(&CueListDto {
        cues: vec![memo(1, "A", 1000)],
        fixtures: vec![fx()],
        ..CueListDto::default()
    })
    .unwrap();
    let st = ws
        .set_show(&ShowDto {
            cues: vec![ShowCueDto {
                name: "B".into(),
                duration_ms: 5,
            }],
        })
        .unwrap();
    assert_eq!(st.show.cues[0].name, "B");
    assert_eq!(st.cue_list.fixtures, vec![fx()]);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn problems_name_the_cue_and_the_fixture() {
    let root = tmp("c");
    let mut ws = ProjectWorkspace::create(&root.join("S.cablepath")).unwrap();
    let mut dup = fx();
    dup.id = "f2".into();
    dup.address = 2;
    let osc = CueDto {
        id: 4,
        kind: "osc".into(),
        osc_address: "cue/1/start".into(),
        armed: true,
        cont: "none".into(),
        ..CueDto::default()
    };
    let list = CueListDto {
        cues: vec![
            light(1, "Nope=full", 0),
            light(2, "\"Front Wash\"=full", 0),
            osc,
        ],
        fixtures: vec![fx(), dup],
        ..CueListDto::default()
    };
    let p = ws.set_cue_list(&list).unwrap().cue_problems;
    assert!(
        p.iter()
            .any(|x| x.cue_id == Some(1) && x.level == "bad" && x.text.contains("Nope")),
        "{p:?}"
    );
    assert!(
        p.iter()
            .any(|x| x.cue_id == Some(4) && x.text.contains("OSC"))
    );
    assert!(
        p.iter()
            .any(|x| x.fixture_id.is_some() && x.level == "warn"),
        "overlap is a warning"
    );
    assert!(
        p.iter().any(|x| x.cue_id == Some(2) && x.level == "bad"),
        "the name is used twice so cue 2 is refused"
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn refused_saves_change_nothing() {
    let root = tmp("d");
    let mut ws = ProjectWorkspace::create(&root.join("S.cablepath")).unwrap();
    let good = CueListDto {
        cues: vec![memo(1, "A", 1)],
        fixtures: vec![],
        ..CueListDto::default()
    };
    ws.set_cue_list(&good).unwrap();
    let mut no_proto = light(2, "1=full", 0);
    no_proto.protocol.clear();
    assert!(
        ws.set_cue_list(&CueListDto {
            cues: vec![memo(1, "A", 1), no_proto],
            fixtures: vec![],
            ..CueListDto::default()
        })
        .is_err()
    );
    let mut bad_kind = memo(2, "B", 1);
    bad_kind.kind = "teleport".into();
    assert!(
        ws.set_cue_list(&CueListDto {
            cues: vec![bad_kind],
            fixtures: vec![],
            ..CueListDto::default()
        })
        .is_err()
    );
    assert!(
        ws.set_cue_list(&CueListDto {
            cues: vec![memo(1, "A", 1), memo(1, "dup", 1)],
            fixtures: vec![],
            ..CueListDto::default()
        })
        .is_err()
    );
    assert_eq!(ws.state().unwrap().cue_list, good);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn the_stored_list_drives_the_engine_and_the_lights() {
    let list = CueListDto {
        cues: vec![light(1, "\"Front Wash\".Red=50%", 1000), memo(2, "Next", 0)],
        fixtures: vec![fx()],
        ..CueListDto::default()
    };
    let mut engine = cablepath_showctl::Engine::new(showcontrol::engine_cues(&list).unwrap());
    let fired = engine.go(0);
    let cablepath_showctl::CueKind::Light {
        spec,
        channels,
        fade_ms,
    } = &fired[0].kind
    else {
        panic!("light cue")
    };
    let groups = cablepath_showctl::resolve(channels, &showcontrol::fixtures(&list), spec).unwrap();
    let mut lights = cablepath_showctl::Lights::new();
    lights.apply(
        &groups[0].spec,
        &groups[0].levels,
        *fade_ms,
        fired[0].at_ms,
        false,
    );
    assert_eq!(lights.tick(500)[0].data, vec![64, 0]);
    assert_eq!(lights.tick(1000)[0].data, vec![128, 0]);
    // Auto-follow starts the next cue when the fade ends.
    assert_eq!(engine.tick(1000)[0].cue_id, 2);
}

#[test]
fn deleting_the_last_cue_does_not_bring_the_old_run_of_show_back() {
    let root = tmp("old");
    let mut ws = ProjectWorkspace::create(&root.join("S.cablepath")).unwrap();
    ws.set_show(&ShowDto {
        cues: vec![ShowCueDto {
            name: "Old".into(),
            duration_ms: 1000,
        }],
    })
    .unwrap();
    let mut l = ws.state().unwrap().cue_list;
    assert_eq!(l.cues[0].name, "Old");
    l.cues.clear();
    let st = ws.set_cue_list(&l).unwrap();
    assert!(st.cue_list.cues.is_empty());
    let _ = std::fs::remove_dir_all(root);
}
