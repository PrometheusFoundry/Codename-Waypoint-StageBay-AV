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
        ..CueListRecord::default()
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
        ..CueListRecord::default()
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
            ..CueListRecord::default()
        })
        .unwrap();
    assert_eq!(store.load_cue_list().unwrap().cues.len(), 1);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn servers_and_the_new_cue_kinds_round_trip_and_bad_ones_are_refused() {
    let root = tmp();
    let mut store = ProjectStore::create(&root.join("p")).unwrap();
    let r = CueListRecord {
        cues: vec![
            CueRecord {
                id: 1,
                number: "1".into(),
                kind: "server".into(),
                cont: "link".into(),
                payload: r#"{"items":[]}"#.into(),
                armed: true,
                ..CueRecord::default()
            },
            CueRecord {
                id: 2,
                number: "2".into(),
                kind: "goto".into(),
                payload: r#"{"target":"1"}"#.into(),
                cont: "follow".into(),
                armed: true,
                ..CueRecord::default()
            },
            CueRecord {
                id: 3,
                kind: "countdown".into(),
                cont: "none".into(),
                payload: r#"{"after_ms":5000}"#.into(),
                armed: true,
                ..CueRecord::default()
            },
        ],
        servers: vec![
            ServerRecord {
                id: "srv-a".into(),
                kind: "resolume".into(),
                name: "Arena".into(),
                host: "192.168.1.20".into(),
                port: 8080,
                osc_port: 7000,
                universe: 0,
                elements: "[]".into(),
            },
            ServerRecord {
                id: "srv-b".into(),
                kind: "artnet".into(),
                name: "Lights".into(),
                host: "10.0.0.9".into(),
                port: 0,
                osc_port: 0,
                universe: 2,
                elements: r#"[{"kind":"trigger"}]"#.into(),
            },
        ],
        ..CueListRecord::default()
    };
    store.save_cue_list(&r).unwrap();
    assert_eq!(store.load_cue_list().unwrap(), r);
    let mut bad = r.clone();
    bad.cues[0].payload = "{not json".into();
    assert!(store.save_cue_list(&bad).is_err(), "payload must be JSON");
    let mut bad = r.clone();
    bad.servers[0].kind = "qlab".into();
    assert!(store.save_cue_list(&bad).is_err(), "unknown server kind");
    let mut bad = r.clone();
    bad.servers[1].id = "srv-a".into();
    assert!(store.save_cue_list(&bad).is_err(), "duplicate server id");
    let mut bad = r.clone();
    bad.servers[0].elements = "nope".into();
    assert!(store.save_cue_list(&bad).is_err(), "elements must be JSON");
    assert_eq!(store.load_cue_list().unwrap(), r, "failed saves roll back");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_project_saved_before_the_new_kinds_keeps_its_cues_on_upgrade() {
    use rusqlite::Connection;
    let root = tmp();
    let dir = root.join("p");
    drop(ProjectStore::create(&dir).unwrap());
    // Put the database back at version 28 with an old-style cue in it.
    let db = dir.join("data").join("project.sqlite");
    let conn = Connection::open(&db).unwrap();
    conn.execute_batch(
        "DROP TABLE cable_label_template; DROP TABLE cable_id_counter; DROP TABLE cable_id_rule; DROP TABLE cable_sections; ALTER TABLE traced_routes DROP COLUMN section; ALTER TABLE traced_routes DROP COLUMN route_type; DROP TABLE sf_checkout_log; DROP TABLE doc_stamp; DROP TABLE net_routes; DROP TABLE ceiling_height_history; DROP TABLE ceiling_height; DROP TABLE intake_project; DROP TABLE audio_strips; ALTER TABLE light_fixtures DROP COLUMN grp; ALTER TABLE light_fixtures DROP COLUMN plot_x_mm; ALTER TABLE light_fixtures DROP COLUMN plot_y_mm; DROP TABLE gear_list_project; DROP TABLE show_plan; DROP TABLE ip_plan_project; DROP TABLE rack_project; DROP TABLE stock_item_revisions; DROP TABLE stock_items; DROP TABLE cues; DROP TABLE show_servers; DROP TABLE IF EXISTS rigging_project; DELETE FROM schema_migrations WHERE version > 28;",
    )
    .unwrap();
    conn.execute_batch(
        "CREATE TABLE cues (id INTEGER PRIMARY KEY, position INTEGER NOT NULL UNIQUE, number TEXT NOT NULL DEFAULT '', name TEXT NOT NULL DEFAULT '', kind TEXT NOT NULL CHECK (kind IN ('memo','wait','light','osc')), duration_ms INTEGER NOT NULL DEFAULT 0, pre_wait_ms INTEGER NOT NULL DEFAULT 0, post_wait_ms INTEGER NOT NULL DEFAULT 0, cont TEXT NOT NULL DEFAULT 'none', armed INTEGER NOT NULL DEFAULT 1, protocol TEXT NOT NULL DEFAULT '', universe INTEGER NOT NULL DEFAULT 0, host TEXT NOT NULL DEFAULT '', channels TEXT NOT NULL DEFAULT '', fade_ms INTEGER NOT NULL DEFAULT 0, osc_address TEXT NOT NULL DEFAULT '', osc_args TEXT NOT NULL DEFAULT '') STRICT;
         INSERT INTO cues (id, position, number, name, kind, duration_ms) VALUES (5, 0, '5', 'Doors', 'wait', 1500);",
    )
    .unwrap();
    drop(conn);
    let store = ProjectStore::open(&dir).unwrap();
    assert_eq!(store.schema_version().unwrap(), LATEST_SCHEMA_VERSION);
    let l = store.load_cue_list().unwrap();
    assert_eq!(l.cues.len(), 1);
    assert_eq!(
        (
            l.cues[0].id,
            l.cues[0].name.as_str(),
            l.cues[0].duration_ms,
            l.cues[0].payload.as_str()
        ),
        (5, "Doors", 1500, "")
    );
    assert!(l.servers.is_empty());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn fixture_group_and_plot_position_round_trip_and_default_to_none() {
    let root = tmp();
    let dir = root.join("p");
    let mut store = ProjectStore::create(&dir).unwrap();
    let placed = FixtureRecord {
        id: "fx2".into(),
        name: "Spot".into(),
        address: 10,
        group: "Front".into(),
        plot_x_mm: Some(-2500),
        plot_y_mm: Some(4000),
        ..fixture()
    };
    let r = CueListRecord {
        fixtures: vec![fixture(), placed],
        ..CueListRecord::default()
    };
    store.save_cue_list(&r).unwrap();
    drop(store);
    let back = ProjectStore::open(&dir).unwrap().load_cue_list().unwrap();
    assert_eq!(back, r);
    assert_eq!(back.fixtures[0].group, "");
    assert_eq!(back.fixtures[0].plot_x_mm, None);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn media_cues_round_trip_and_an_unknown_kind_is_still_refused() {
    let root = tmp();
    let mut store = ProjectStore::create(&root.join("p")).unwrap();
    let r = CueListRecord {
        cues: vec![CueRecord {
            id: 1,
            number: "1".into(),
            kind: "media".into(),
            cont: "none".into(),
            duration_ms: 12_000,
            payload: r#"{"kind":"video","file":"intro.mp4","output":"main"}"#.into(),
            armed: true,
            ..CueRecord::default()
        }],
        ..CueListRecord::default()
    };
    store.save_cue_list(&r).unwrap();
    assert_eq!(store.load_cue_list().unwrap(), r);
    let mut bad = r.clone();
    bad.cues[0].kind = "movie".into();
    assert!(store.save_cue_list(&bad).is_err());
}

#[test]
fn a_note_and_a_colour_flag_round_trip_and_an_unknown_colour_is_refused() {
    let root = tmp();
    let mut store = ProjectStore::create(&root.join("p")).unwrap();
    let r = CueListRecord {
        cues: vec![CueRecord {
            id: 1,
            number: "1".into(),
            kind: "memo".into(),
            cont: "none".into(),
            armed: true,
            notes: "check the \u{e9}clairage\nbefore doors".into(),
            color: "green".into(),
            ..CueRecord::default()
        }],
        ..CueListRecord::default()
    };
    store.save_cue_list(&r).unwrap();
    assert_eq!(store.load_cue_list().unwrap(), r);
    let mut bad = r.clone();
    bad.cues[0].color = "pink".into();
    assert!(store.save_cue_list(&bad).is_err());
}

#[test]
fn triggers_round_trip_and_text_that_is_not_json_is_refused() {
    let root = tmp();
    let mut store = ProjectStore::create(&root.join("p")).unwrap();
    let r = CueListRecord {
        cues: vec![CueRecord {
            id: 1,
            number: "1".into(),
            kind: "memo".into(),
            cont: "none".into(),
            armed: true,
            triggers: r#"[{"kind":"hotkey","key":"F5"},{"kind":"clock","at_ms":73800000}]"#.into(),
            ..CueRecord::default()
        }],
        ..CueListRecord::default()
    };
    store.save_cue_list(&r).unwrap();
    assert_eq!(store.load_cue_list().unwrap(), r);
    let mut bad = r.clone();
    bad.cues[0].triggers = "{not json".into();
    assert!(store.save_cue_list(&bad).is_err());
}

#[test]
fn lower_third_and_still_cues_round_trip_and_slide_is_reserved() {
    let root = tmp();
    let mut store = ProjectStore::create(&root.join("p")).unwrap();
    let cue = |id: i64, kind: &str, payload: &str| CueRecord {
        id,
        number: id.to_string(),
        kind: kind.into(),
        cont: "none".into(),
        duration_ms: 5_000,
        payload: payload.into(),
        armed: true,
        ..CueRecord::default()
    };
    let r = CueListRecord {
        cues: vec![
            cue(1, "lower_third", r#"{"line1":"Ana Roy","line2":"Directrice"}"#),
            cue(2, "still", r#"{"file":"logo.png","anchor":"top_right"}"#),
            cue(3, "slide", "{}"),
        ],
        ..CueListRecord::default()
    };
    store.save_cue_list(&r).unwrap();
    assert_eq!(store.load_cue_list().unwrap(), r);
    let mut bad = r.clone();
    bad.cues[0].kind = "banner".into();
    assert!(store.save_cue_list(&bad).is_err());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_project_at_version_45_keeps_its_cues_when_the_graphics_kinds_arrive() {
    use rusqlite::Connection;
    let root = tmp();
    let dir = root.join("p");
    {
        let mut store = ProjectStore::create(&dir).unwrap();
        let r = CueListRecord {
            cues: vec![CueRecord {
                id: 7,
                number: "7".into(),
                name: "Intro".into(),
                kind: "media".into(),
                cont: "none".into(),
                color: "red".into(),
                notes: "keep me".into(),
                payload: r#"{"kind":"video","file":"a.mp4"}"#.into(),
                armed: true,
                ..CueRecord::default()
            }],
            ..CueListRecord::default()
        };
        store.save_cue_list(&r).unwrap();
    }
    // Back to version 45: the cues table as migration 45 left it (no graphics kinds).
    let db = dir.join("data").join("project.sqlite");
    let conn = Connection::open(&db).unwrap();
    conn.execute_batch(
        "ALTER TABLE cues RENAME TO cues_new;
         CREATE TABLE cues (id INTEGER PRIMARY KEY, position INTEGER NOT NULL UNIQUE, number TEXT NOT NULL DEFAULT '', name TEXT NOT NULL DEFAULT '', kind TEXT NOT NULL CHECK (kind IN ('memo','wait','light','osc','server','goto','countdown','media','control')), duration_ms INTEGER NOT NULL DEFAULT 0, pre_wait_ms INTEGER NOT NULL DEFAULT 0, post_wait_ms INTEGER NOT NULL DEFAULT 0, cont TEXT NOT NULL DEFAULT 'none', armed INTEGER NOT NULL DEFAULT 1, protocol TEXT NOT NULL DEFAULT '', universe INTEGER NOT NULL DEFAULT 0, host TEXT NOT NULL DEFAULT '', channels TEXT NOT NULL DEFAULT '', fade_ms INTEGER NOT NULL DEFAULT 0, osc_address TEXT NOT NULL DEFAULT '', osc_args TEXT NOT NULL DEFAULT '', payload TEXT NOT NULL DEFAULT '', notes TEXT NOT NULL DEFAULT '', color TEXT NOT NULL DEFAULT '', triggers TEXT NOT NULL DEFAULT '') STRICT;
         INSERT INTO cues SELECT * FROM cues_new;
         DROP TABLE cues_new;
         DELETE FROM schema_migrations WHERE version = 46;",
    )
    .unwrap();
    drop(conn);
    let store = ProjectStore::open(&dir).unwrap();
    assert_eq!(store.schema_version().unwrap(), LATEST_SCHEMA_VERSION);
    let l = store.load_cue_list().unwrap();
    assert_eq!(l.cues.len(), 1);
    assert_eq!((l.cues[0].id, l.cues[0].color.as_str(), l.cues[0].notes.as_str()), (7, "red", "keep me"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn the_text_timer_fade_and_group_kinds_are_stored() {
    let root = tmp();
    let dir = root.join("p");
    let mut store = ProjectStore::create(&dir).unwrap();
    let r = CueListRecord {
        cues: ["text", "timer", "fade", "group"]
            .iter()
            .enumerate()
            .map(|(i, k)| CueRecord {
                id: i as i64 + 1,
                kind: (*k).into(),
                cont: "none".into(),
                payload: "{}".into(),
                armed: true,
                ..CueRecord::default()
            })
            .collect(),
        ..CueListRecord::default()
    };
    store.save_cue_list(&r).unwrap();
    assert_eq!(store.load_cue_list().unwrap().cues, r.cues);
    let _ = std::fs::remove_dir_all(root);
}
