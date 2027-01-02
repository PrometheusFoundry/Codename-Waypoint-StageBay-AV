//! Migration 5: the drawing workspace (picks, cable types, notes, slack
//! policies with an append-only history). Synthetic data only.

use cablepath_domain::{Approval, Length, SlackPolicy};
use cablepath_project_store::*;

fn tmp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-ws-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn policy(rev: u32, bp: u32) -> SlackPolicy {
    SlackPolicy {
        id: "SLK-SDI".into(),
        name: "Mou SDI".into(),
        percent_bp: bp,
        min: Length::from_um(914_400),
        max: Length::from_um(4_572_000),
        approval: Approval::Approved {
            by: "TD".into(),
            date: "2026-11-20".into(),
        },
        revision: rev,
    }
}

fn record() -> WorkspaceRecord {
    WorkspaceRecord {
        drawing_source_id: None,
        drawings: Vec::new(),
        inventory_source_id: None,
        pullsheet_source_id: None,
        next_route_number: 4,
        planned: vec![PlannedRecord {
            cable_id: "SDI-001".into(),
            from: "RACK-01".into(),
            to: "PJ-01".into(),
            cable_type: "SDI".into(),
            length_raw: "25'".into(),
            notes: String::new(),
            sheet_row: 2,
            description: "Projecteur salle 517".into(),
            quantity_raw: "2".into(),
            event: "Gala".into(),
            room: "517A".into(),
            system: "Vidéo".into(),
        }],
        // One sheet line served by two routes.
        links: vec![
            SheetLinkRecord {
                cable_id: "SDI-001".into(),
                route_id: "C-001".into(),
            },
            SheetLinkRecord {
                cable_id: "SDI-001".into(),
                route_id: "C-002".into(),
            },
        ],
        routes: vec![
            TracedRecord {
                route_id: "C-001".into(),
                picks: vec!["B:1A".into(), "V:2".into(), "B:2F".into()],
                cable_type: Some("SDI".into()),
                notes: "via passerelle, \"court\"".into(),
                drawing_source_id: None,
                department: Some("audio".into()),
                route_type: None,
                section: None,
            },
            TracedRecord {
                route_id: "C-002".into(),
                picks: vec!["B:1A".into(), "B:30".into()],
                cable_type: None,
                notes: String::new(),
                drawing_source_id: None,
                department: None,
                route_type: None,
                section: None,
            },
        ],
        slack: vec![
            SlackRecord {
                family: None,
                policy: SlackPolicy {
                    id: "SLK-DEFAUT".into(),
                    name: "Mou (défaut)".into(),
                    approval: Approval::Pending,
                    ..policy(1, 1_000)
                },
            },
            SlackRecord {
                family: Some("SDI".into()),
                policy: policy(1, 1_500),
            },
        ],
        runs: vec![SharedRunRecord {
            run_id: "PC-01".into(),
            name: "FOH \u{2192} sc\u{e8}ne".into(),
            picks: vec!["B:1A".into(), "p:10,20".into(), "V:2".into()],
            drawing_source_id: None,
        }],
        next_run_number: 2,
        cable_types: vec![
            CableTypeRecord {
                type_id: "CT-001".into(),
                name: "XLR3 Mogami".into(),
                category: "Audio".into(),
                manufacturer: "Mogami".into(),
                part_number: "2534".into(),
                description: "Micro, quarte".into(),
                connector: "XLR3".into(),
                color: "#22c3ee".into(),
                default_quantity: 1,
                notes: String::new(),
                stock: StockSource::Own,
                lengths_um: vec![3_048_000, 7_620_000, 15_240_000],
                archived: false,
                revision: 2,
            },
            CableTypeRecord {
                type_id: "CT-002".into(),
                name: "SDI".into(),
                connector: "BNC".into(),
                color: "#f5a524".into(),
                default_quantity: 2,
                stock: StockSource::Inventory,
                archived: true,
                revision: 1,
                ..Default::default()
            },
        ],
        next_type_number: 3,
        // Header line 3 under a title; columns chosen by hand.
        sheet_reading: Some(SheetReadingRecord {
            worksheet: Some("Tirage".into()),
            header_line: 3,
            headers: vec![
                "Ref".into(),
                String::new(),
                "Départ".into(),
                "Arrivée".into(),
            ],
            manual: true,
            columns: [
                Some(0),
                Some(2),
                Some(3),
                None,
                None,
                None,
                Some(1),
                None,
                None,
                None,
                None,
            ],
        }),
        sheet_edits: Vec::new(),
    }
}

#[test]
fn a_new_project_has_an_empty_workspace_and_schema_5() {
    let dir = tmp("new").join("p.cablepath");
    let store = ProjectStore::create(&dir).unwrap();
    assert_eq!(store.schema_version().unwrap(), LATEST_SCHEMA_VERSION);
    const { assert!(LATEST_SCHEMA_VERSION >= 5) };
    assert_eq!(store.load_workspace().unwrap(), WorkspaceRecord::default());
}

#[test]
fn workspace_round_trips_after_reopen() {
    let dir = tmp("rt").join("p.cablepath");
    let mut store = ProjectStore::create(&dir).unwrap();
    store.save_workspace(&record()).unwrap();
    drop(store);
    let store = ProjectStore::open(&dir).unwrap();
    assert_eq!(store.load_workspace().unwrap(), record());
}

#[test]
fn saving_again_replaces_routes_and_appends_slack_history() {
    let dir = tmp("hist").join("p.cablepath");
    let mut store = ProjectStore::create(&dir).unwrap();
    store.save_workspace(&record()).unwrap();
    assert_eq!(store.slack_history_len().unwrap(), 2);
    // Same revisions again: nothing new in the history.
    store.save_workspace(&record()).unwrap();
    assert_eq!(store.slack_history_len().unwrap(), 2);
    // SDI revised, default removed, one route removed.
    let mut w = record();
    w.routes.pop();
    w.slack = vec![SlackRecord {
        family: Some("SDI".into()),
        policy: policy(2, 2_000),
    }];
    store.save_workspace(&w).unwrap();
    assert_eq!(store.load_workspace().unwrap(), w);
    // + SDI rev 2, + default removal.
    assert_eq!(store.slack_history_len().unwrap(), 4);
    assert_eq!(
        store.slack_revision_marks().unwrap(),
        vec![(None, 1), (Some("SDI".to_string()), 2)]
    );
}

#[test]
fn an_unknown_source_id_is_refused_and_nothing_changes() {
    let dir = tmp("fk").join("p.cablepath");
    let mut store = ProjectStore::create(&dir).unwrap();
    store.save_workspace(&record()).unwrap();
    let mut w = record();
    w.drawing_source_id = Some("SRC-000000000000".into());
    w.routes.clear();
    assert!(store.save_workspace(&w).is_err());
    assert_eq!(store.load_workspace().unwrap(), record());
}

#[test]
fn shared_runs_round_trip_and_a_run_never_holds_a_run() {
    let dir = tmp("runs").join("p.cablepath");
    let mut store = ProjectStore::create(&dir).unwrap();
    let mut w = record();
    w.routes[1].picks = vec!["s:PC-01".into(), "B:30".into()];
    store.save_workspace(&w).unwrap();
    drop(store);
    let mut store = ProjectStore::open(&dir).unwrap();
    assert_eq!(store.load_workspace().unwrap(), w);
    // The schema refuses a run inside a run and a run id with ':'.
    let mut bad = w.clone();
    bad.runs[0].picks.push("s:PC-01".into());
    assert!(store.save_workspace(&bad).is_err());
    let mut bad = w.clone();
    bad.runs[0].run_id = "PC:01".into();
    assert!(store.save_workspace(&bad).is_err());
    assert_eq!(store.load_workspace().unwrap(), w);
}

#[test]
fn a_version_6_project_migrates_to_shared_runs_with_its_routes_kept() {
    let dir = tmp("v6");
    let project = dir.join("old.cablepath");
    let data = project.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let conn = rusqlite::Connection::open(data.join("project.sqlite")).unwrap();
    conn.execute_batch(
        "CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, name TEXT NOT NULL,
         applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP) STRICT;",
    )
    .unwrap();
    for v in 1..=6 {
        conn.execute_batch(migration_sql(v).unwrap()).unwrap();
        conn.execute(
            "INSERT INTO schema_migrations (version, name) VALUES (?1, 'old')",
            [v],
        )
        .unwrap();
    }
    conn.execute_batch(
        "UPDATE workspace SET next_route_number = 3;
         INSERT INTO traced_routes (position, route_id, notes) VALUES (0, 'C-002', 'n');
         INSERT INTO traced_picks VALUES (0, 0, 'B:1A'), (0, 1, 'B:30');",
    )
    .unwrap();
    conn.pragma_update(None, "application_id", APPLICATION_ID)
        .unwrap();
    drop(conn);
    let store = ProjectStore::open(&project).unwrap();
    assert_eq!(store.schema_version().unwrap(), LATEST_SCHEMA_VERSION);
    let w = store.load_workspace().unwrap();
    assert_eq!(w.next_route_number, 3);
    assert_eq!(w.next_run_number, 1);
    assert!(w.runs.is_empty());
    assert_eq!(w.routes.len(), 1);
    assert_eq!(w.routes[0].picks, ["B:1A", "B:30"]);
}

#[test]
fn cable_types_round_trip_and_every_revision_is_kept_once() {
    let dir = tmp("lib").join("p.cablepath");
    let mut store = ProjectStore::create(&dir).unwrap();
    store.save_workspace(&record()).unwrap();
    store.save_workspace(&record()).unwrap();
    assert_eq!(store.cable_type_history_len().unwrap(), 2);
    let mut w = record();
    w.cable_types[0].lengths_um.push(30_480_000);
    w.cable_types[0].revision = 3;
    store.save_workspace(&w).unwrap();
    assert_eq!(store.cable_type_history_len().unwrap(), 3);
    drop(store);
    let mut store = ProjectStore::open(&dir).unwrap();
    assert_eq!(store.load_workspace().unwrap(), w);
    // Names are unique ignoring case; colours are #rrggbb; lengths > 0.
    let mut bad = w.clone();
    bad.cable_types[1].name = "xlr3 mogami".into();
    assert!(store.save_workspace(&bad).is_err());
    let mut bad = w.clone();
    bad.cable_types[0].color = "red".into();
    assert!(store.save_workspace(&bad).is_err());
    let mut bad = w.clone();
    bad.cable_types[0].lengths_um.push(0);
    assert!(store.save_workspace(&bad).is_err());
    assert_eq!(store.load_workspace().unwrap(), w);
}

#[test]
fn a_version_8_project_keeps_its_sheet_lines_with_empty_new_columns() {
    let dir = tmp("v8");
    let project = dir.join("old.cablepath");
    let data = project.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let conn = rusqlite::Connection::open(data.join("project.sqlite")).unwrap();
    conn.execute_batch(
        "CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, name TEXT NOT NULL,
         applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP) STRICT;",
    )
    .unwrap();
    for v in 1..=8 {
        conn.execute_batch(migration_sql(v).unwrap()).unwrap();
        conn.execute(
            "INSERT INTO schema_migrations (version, name) VALUES (?1, 'old')",
            [v],
        )
        .unwrap();
    }
    conn.execute_batch(
        "INSERT INTO planned_cables VALUES (0, 'SDI-001', 'RACK', 'PJ', 'SDI', '25 ft', '', 2);",
    )
    .unwrap();
    conn.pragma_update(None, "application_id", APPLICATION_ID)
        .unwrap();
    drop(conn);
    let store = ProjectStore::open(&project).unwrap();
    assert_eq!(store.schema_version().unwrap(), LATEST_SCHEMA_VERSION);
    let w = store.load_workspace().unwrap();
    assert_eq!(w.planned.len(), 1);
    let p = &w.planned[0];
    assert_eq!(
        (p.cable_id.as_str(), p.length_raw.as_str()),
        ("SDI-001", "25 ft")
    );
    assert_eq!(
        (
            p.description.as_str(),
            p.quantity_raw.as_str(),
            p.event.as_str(),
            p.room.as_str(),
            p.system.as_str()
        ),
        ("", "", "", "", "")
    );
}

#[test]
fn a_version_9_project_links_each_route_to_the_line_with_its_id() {
    let dir = tmp("v9");
    let project = dir.join("old.cablepath");
    let data = project.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let conn = rusqlite::Connection::open(data.join("project.sqlite")).unwrap();
    conn.execute_batch(
        "CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, name TEXT NOT NULL,
         applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP) STRICT;",
    )
    .unwrap();
    for v in 1..=9 {
        conn.execute_batch(migration_sql(v).unwrap()).unwrap();
        conn.execute(
            "INSERT INTO schema_migrations (version, name) VALUES (?1, 'old')",
            [v],
        )
        .unwrap();
    }
    conn.execute_batch(
        "INSERT INTO planned_cables (position, cable_id, from_tag, to_tag, cable_type, length_raw, notes, sheet_row)
             VALUES (0, 'SPK-01', 'RACK', 'SPK', 'XLR3', '', '', 2),
                    (1, 'PJ-01', 'RACK', 'PJ', 'SDI', '', '', 3);
         INSERT INTO traced_routes (position, route_id) VALUES (0, 'C-001'), (1, 'PJ-01');",
    )
    .unwrap();
    conn.pragma_update(None, "application_id", APPLICATION_ID)
        .unwrap();
    drop(conn);
    let store = ProjectStore::open(&project).unwrap();
    let w = store.load_workspace().unwrap();
    // Only the same-id pair: C-001 was never linked to anything.
    assert_eq!(
        w.links,
        [SheetLinkRecord {
            cable_id: "PJ-01".into(),
            route_id: "PJ-01".into()
        }]
    );
}

#[test]
fn the_sheet_reading_is_saved_replaced_and_cleared() {
    let dir = tmp("reading");
    let mut store = ProjectStore::create(&dir.join("r.cablepath")).unwrap();
    let mut w = record();
    store.save_workspace(&w).unwrap();
    assert_eq!(
        store.load_workspace().unwrap().sheet_reading,
        w.sheet_reading
    );
    // A CSV (no worksheet), columns found from the names.
    w.sheet_reading = Some(SheetReadingRecord {
        worksheet: None,
        header_line: 1,
        headers: vec!["Câble".into(), "De".into(), "À".into()],
        manual: false,
        columns: [
            Some(0),
            Some(1),
            Some(2),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        ],
    });
    store.save_workspace(&w).unwrap();
    assert_eq!(store.load_workspace().unwrap(), w);
    w.sheet_reading = None;
    store.save_workspace(&w).unwrap();
    assert_eq!(store.load_workspace().unwrap().sheet_reading, None);
    // A reading without the three required columns is refused, and the
    // saved workspace is untouched (one transaction).
    let mut bad = record();
    bad.sheet_reading.as_mut().unwrap().columns[1] = None;
    assert!(store.save_workspace(&bad).is_err());
    assert_eq!(store.load_workspace().unwrap(), w);
}

#[test]
fn sheet_edits_are_saved_beside_the_sheet_and_every_change_is_in_the_history() {
    let dir = tmp("edits");
    let mut store = ProjectStore::create(&dir.join("e.cablepath")).unwrap();
    let mut w = record();
    let edit = |field: &str, value: &str, original: &str| SheetEditRecord {
        cable_id: "SDI-001".into(),
        field: field.into(),
        value: value.into(),
        original: original.into(),
    };
    w.sheet_edits = vec![edit("quantity", "1", "2"), edit("to", "PJ-02", "PJ-01")];
    store.save_workspace(&w).unwrap();
    let back = store.load_workspace().unwrap();
    assert_eq!(back.sheet_edits, w.sheet_edits);
    // The sheet's own values are untouched.
    assert_eq!(back.planned[0].quantity_raw, "2");
    assert_eq!(back.planned[0].to, "PJ-01");
    // Saving the same edits again adds nothing to the history.
    store.save_workspace(&w).unwrap();
    // Change one, remove the other.
    w.sheet_edits = vec![edit("quantity", "3", "2")];
    store.save_workspace(&w).unwrap();
    let h: Vec<_> = store
        .sheet_edit_history()
        .unwrap()
        .into_iter()
        .map(|e| (e.field, e.value, e.original))
        .collect();
    let s = |v: &str| v.to_string();
    assert_eq!(
        h,
        [
            (s("quantity"), Some(s("1")), s("2")),
            (s("to"), Some(s("PJ-02")), s("PJ-01")),
            (s("quantity"), Some(s("3")), s("2")),
            (s("to"), None, s("PJ-01")),
        ]
    );
    // The history cannot be changed.
    let conn = rusqlite::Connection::open(dir.join("e.cablepath/data/project.sqlite")).unwrap();
    assert!(conn.execute("DELETE FROM sheet_edit_history", []).is_err());
    assert!(
        conn.execute("UPDATE sheet_edit_history SET value = 'x'", [])
            .is_err()
    );
    // A field that is not editable is refused by the schema.
    w.sheet_edits = vec![edit("length", "9", "")];
    assert!(store.save_workspace(&w).is_err());
}

#[test]
fn led_project_json_round_trips_and_clears() {
    let mut store = ProjectStore::create(&tmp("led-project").join("p.cablepath")).unwrap();
    assert_eq!(store.load_led_project().unwrap(), None);
    store.save_led_project(Some("{\"name\":\"a\"}")).unwrap();
    assert_eq!(
        store.load_led_project().unwrap().as_deref(),
        Some("{\"name\":\"a\"}")
    );
    store.save_led_project(Some("{\"name\":\"b\"}")).unwrap();
    assert_eq!(
        store.load_led_project().unwrap().as_deref(),
        Some("{\"name\":\"b\"}")
    );
    // Text that is not JSON is refused by the table, not stored.
    assert!(store.save_led_project(Some("not json")).is_err());
    store.save_led_project(None).unwrap();
    assert_eq!(store.load_led_project().unwrap(), None);
}

#[test]
fn a_version_19_project_gets_its_drawing_list_and_route_ownership() {
    // Migration 22 (ADR-0011 stage A): the one drawing becomes the first
    // entry of the drawing list and owns every existing route and run.
    let dir = tmp("v19");
    let project = dir.join("old.cablepath");
    let data = project.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let conn = rusqlite::Connection::open(data.join("project.sqlite")).unwrap();
    conn.execute_batch(
        "CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, name TEXT NOT NULL,
         applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP) STRICT;",
    )
    .unwrap();
    for v in 1..=19 {
        conn.execute_batch(migration_sql(v).unwrap()).unwrap();
        conn.execute(
            "INSERT INTO schema_migrations (version, name) VALUES (?1, 'old')",
            [v],
        )
        .unwrap();
    }
    conn.execute_batch(&format!(
        "INSERT INTO source_files (id, sha256, original_name, original_path, policy, stored_path,
                                  media_type, size_bytes)
         VALUES ('SRC-1', '{}', 'plan.dxf', '/x/plan.dxf', 'copy', 'sources/originals/a', 'image/vnd.dxf', 1);
         UPDATE workspace SET drawing_source_id = 'SRC-1', next_route_number = 2;
         INSERT INTO traced_routes (position, route_id, notes) VALUES (0, 'C-001', '');
         INSERT INTO traced_picks VALUES (0, 0, 'B:1A'), (0, 1, 'B:30');
         INSERT INTO shared_runs (position, run_id, name) VALUES (0, 'PC-01', 'run');
         INSERT INTO shared_run_picks VALUES (0, 0, 'B:1A');",
        "a".repeat(64)
    ))
    .unwrap();
    conn.pragma_update(None, "application_id", APPLICATION_ID)
        .unwrap();
    drop(conn);
    let mut store = ProjectStore::open(&project).unwrap();
    assert_eq!(store.schema_version().unwrap(), LATEST_SCHEMA_VERSION);
    let w = store.load_workspace().unwrap();
    assert_eq!(w.drawings, ["SRC-1"]);
    assert_eq!(w.routes[0].drawing_source_id.as_deref(), Some("SRC-1"));
    assert_eq!(w.runs[0].drawing_source_id.as_deref(), Some("SRC-1"));
    // Saving it back keeps ownership and the list.
    store.save_workspace(&w).unwrap();
    assert_eq!(store.load_workspace().unwrap(), w);
    // A project with no drawing has an empty list and unowned records.
    let empty = dir.join("empty.cablepath");
    let mut s = ProjectStore::create(&empty).unwrap();
    s.save_workspace(&record()).unwrap();
    let w = s.load_workspace().unwrap();
    assert!(w.drawings.is_empty());
    assert!(w.routes.iter().all(|r| r.drawing_source_id.is_none()));
}

#[test]
fn cable_departments_are_seeded_styled_and_unique() {
    let dir = tmp("cabdept").join("p.cablepath");
    let mut s = ProjectStore::create(&dir).unwrap();
    let keys: Vec<_> = s
        .cable_departments()
        .unwrap()
        .into_iter()
        .map(|d| (d.key, d.color))
        .collect();
    assert_eq!(
        keys.iter().map(|k| k.0.as_str()).collect::<Vec<_>>(),
        ["electrical", "audio", "video", "lighting"]
    );
    s.set_cable_department_style("audio", Some("#AABBCC"), Some(false))
        .unwrap();
    assert!(
        s.set_cable_department_style("audio", Some("blue"), None)
            .is_err()
    );
    assert!(
        s.set_cable_department_style("nope", None, Some(true))
            .is_err()
    );
    let d = s.add_cable_department("Rigging Plan", "#00ff88").unwrap();
    assert_eq!(d.key, "rigging_plan");
    assert!(s.add_cable_department("rigging plan", "#00ff88").is_err());
    drop(s);
    let s = ProjectStore::open(&dir).unwrap();
    let all = s.cable_departments().unwrap();
    assert_eq!(all.len(), 5);
    let audio = all.iter().find(|d| d.key == "audio").unwrap();
    assert!(!audio.visible);
    assert_eq!(audio.color.to_lowercase(), "#aabbcc");
}
