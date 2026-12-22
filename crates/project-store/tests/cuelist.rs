//! Migration 17: cue list and lighting patch. Synthetic data only.

use cablepath_project_store::*;

fn tmp() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-cuelist-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn light(id: i64) -> CueRecord {
    CueRecord {
        id,
        number: format!("L{id}"),
        name: "Wash up".into(),
        kind: "light".into(),
        cont: "follow".into(),
        armed: false,
        protocol: "sacn".into(),
        universe: 1,
        channels: "\"Front Wash\"=full".into(),
        fade_ms: 2000,
        pre_wait_ms: 250,
        ..CueRecord::default()
    }
}

fn fixture() -> FixtureRecord {
    FixtureRecord {
        id: "fx1".into(),
        name: "Front Wash".into(),
        protocol: "sacn".into(),
        universe: 1,
        address: 1,
        attrs: vec!["Red".into(), "Green".into(), "Blue".into()],
        ..FixtureRecord::default()
    }
}

#[test]
fn cue_list_and_patch_round_trip_in_order() {
    let root = tmp();
    let dir = root.join("p");
    let mut store = ProjectStore::create(&dir).unwrap();
    assert_eq!(store.schema_version().unwrap(), LATEST_SCHEMA_VERSION);
    const { assert!(LATEST_SCHEMA_VERSION >= 17) };
    assert_eq!(store.load_cue_list().unwrap(), CueListRecord::default());
    let r = CueListRecord {
        cues: vec![
            CueRecord {
                id: 7,
                kind: "memo".into(),
                name: "Doors".into(),
                cont: "none".into(),
                armed: true,
                ..CueRecord::default()
            },
            light(3),
            CueRecord {
                id: 9,
                kind: "osc".into(),
                osc_address: "/cue/12/start".into(),
                osc_args: "a\nb".into(),
                cont: "continue".into(),
                post_wait_ms: 500,
                armed: true,
                ..CueRecord::default()
            },
        ],
        fixtures: vec![fixture()],
        start_ms: Some(32_400_000),
    };
    store.save_cue_list(&r).unwrap();
    drop(store);
    let store = ProjectStore::open(&dir).unwrap();
    assert_eq!(
        store.load_cue_list().unwrap(),
        r,
        "order, ids and every field kept"
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn bad_saves_roll_back_and_leave_the_old_list() {
    let root = tmp();
    let mut store = ProjectStore::create(&root.join("p")).unwrap();
    let good = CueListRecord {
        cues: vec![light(1)],
        fixtures: vec![fixture()],
        start_ms: None,
    };
    store.save_cue_list(&good).unwrap();
    let mut bad = good.clone();
    bad.cues.push(CueRecord {
        id: 2,
        kind: "teleport".into(),
        ..CueRecord::default()
    });
    assert!(store.save_cue_list(&bad).is_err(), "unknown kind refused");
    let mut dup = good.clone();
    dup.cues.push(light(1));
    assert!(store.save_cue_list(&dup).is_err(), "duplicate id refused");
    let mut neg = good.clone();
    neg.cues[0].fade_ms = -1;
    assert!(store.save_cue_list(&neg).is_err(), "negative fade refused");
    let mut nl = good.clone();
    nl.fixtures[0].attrs[0] = "Re\nd".into();
    assert!(
        store.save_cue_list(&nl).is_err(),
        "line break in attribute refused"
    );
    let mut late = good.clone();
    late.start_ms = Some(86_400_000);
    assert!(
        store.save_cue_list(&late).is_err(),
        "a start after midnight refused"
    );
    assert_eq!(store.load_cue_list().unwrap(), good);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn an_old_run_of_show_reads_as_memo_cues_without_writing() {
    let root = tmp();
    let mut store = ProjectStore::create(&root.join("p")).unwrap();
    store
        .save_show(&ShowRecord {
            cues: vec![("Start".into(), 1000), ("End".into(), 0)],
        })
        .unwrap();
    let l = store.load_cue_list().unwrap();
    assert_eq!(l.cues.len(), 2);
    assert_eq!(
        (
            l.cues[0].id,
            l.cues[0].number.as_str(),
            l.cues[0].kind.as_str(),
            l.cues[0].duration_ms
        ),
        (1, "1", "memo", 1000)
    );
    assert_eq!(l.cues[1].name, "End");
    assert!(l.cues.iter().all(|c| c.armed && c.cont == "none"));
    // Saving a real list wins over the old show from then on.
    store
        .save_cue_list(&CueListRecord {
            cues: vec![light(5)],
            fixtures: vec![],
            start_ms: None,
        })
        .unwrap();
    assert_eq!(store.load_cue_list().unwrap().cues.len(), 1);
    let _ = std::fs::remove_dir_all(root);
}
