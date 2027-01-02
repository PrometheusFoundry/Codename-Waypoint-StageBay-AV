//! Migration 18: Master Show File, departments, records and their append-only
//! history (ADR-0010 phase 1). Synthetic data only.

use cablepath_project_store::*;
use cablepath_showfile::{ProjectStatus, WriteError};

fn tmp() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-sf-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn dept(id: &str, key: &str) -> SfDepartment {
    SfDepartment {
        id: id.into(),
        key: key.into(),
        name_fr: key.into(),
        name_en: key.into(),
        ..Default::default()
    }
}

fn w<'a>(
    id: &'a str,
    kind: &'a str,
    owner: Option<&'a str>,
    payload: &'a str,
    base: Option<i64>,
) -> SfWrite<'a> {
    SfWrite {
        id,
        kind,
        owner_dept: owner,
        source_ref: None,
        payload,
        base_revision: base,
        actor: "tester",
        note: "",
    }
}

fn store() -> (std::path::PathBuf, ProjectStore) {
    let root = tmp();
    let dir = root.join("p");
    let s = ProjectStore::create(&dir).unwrap();
    (dir, s)
}

fn show_err(e: StoreError) -> WriteError {
    match e {
        StoreError::ShowFile(w) => w,
        other => panic!("expected a show file error, got {other:?}"),
    }
}

#[test]
fn master_is_created_once_and_edited_with_revisions() {
    let (dir, mut s) = store();
    assert!(!s.has_master().unwrap());
    assert_eq!(s.show_info().unwrap(), None);
    let info = ShowInfo {
        name: "Gala \"Été\" \\ 2027".into(),
        project_number: "P-100".into(),
        client: "Client synthétique".into(),
        venue: "Salle 710".into(),
        status: ProjectStatus::Prep,
    };
    s.create_master(&info, "td").unwrap();
    assert_eq!(
        show_err(s.create_master(&info, "td").unwrap_err()),
        WriteError::MasterExists
    );
    assert_eq!(
        s.show_info().unwrap(),
        Some((info.clone(), 1)),
        "quotes and backslashes survive"
    );
    let mut next = info.clone();
    next.status = ProjectStatus::OnSite;
    assert_eq!(s.update_show_info(&next, 1, "td", "load-in").unwrap(), 2);
    assert!(matches!(
        show_err(s.update_show_info(&info, 1, "pm", "stale").unwrap_err()),
        WriteError::StaleBase { current: 2, .. }
    ));
    drop(s);
    let s = ProjectStore::open(&dir).unwrap();
    assert_eq!(
        s.show_info().unwrap().unwrap().0.status,
        ProjectStatus::OnSite
    );
    let h = s.record_history("show").unwrap();
    assert_eq!(h.len(), 2, "the refused write left no revision");
    assert_eq!(h[1].note, "load-in");
    assert!(
        s.list_records(&RecordFilter::default()).unwrap().is_empty(),
        "show.info is not listed"
    );
}

#[test]
fn update_before_master_is_refused() {
    let (_d, mut s) = store();
    let e = s
        .update_show_info(
            &ShowInfo {
                name: "x".into(),
                ..Default::default()
            },
            1,
            "td",
            "",
        )
        .unwrap_err();
    assert_eq!(show_err(e), WriteError::NoMaster);
    let e = s
        .create_master(
            &ShowInfo {
                name: "  ".into(),
                ..Default::default()
            },
            "td",
        )
        .unwrap_err();
    assert_eq!(show_err(e), WriteError::BlankName);
}

#[test]
fn records_have_owner_revision_and_a_history_that_never_shrinks() {
    let (dir, mut s) = store();
    s.add_department(&dept("d-video", "video"), "td").unwrap();
    s.add_department(&dept("d-light", "lighting"), "td")
        .unwrap();
    assert_eq!(
        show_err(s.add_department(&dept("d-x", "video"), "td").unwrap_err()),
        WriteError::DuplicateDepartment("video".into()),
        "keys are unique"
    );
    let r1 = s
        .put_record(&w(
            "wall-1",
            "led_wall",
            Some("d-video"),
            r#"{"cols":10,"rows":4}"#,
            None,
        ))
        .unwrap();
    assert_eq!(r1, 1);
    let r2 = s
        .put_record(&SfWrite {
            note: "taller",
            ..w(
                "wall-1",
                "led_wall",
                Some("d-video"),
                r#"{"cols":10,"rows":5}"#,
                Some(1),
            )
        })
        .unwrap();
    assert_eq!(r2, 2);
    let rec = s.get_record("wall-1").unwrap().unwrap();
    assert_eq!(
        (rec.revision, rec.owner_dept.as_deref()),
        (2, Some("d-video"))
    );
    assert_eq!(rec.payload, r#"{"cols":10,"rows":5}"#);
    // ownership transfer is itself a revision
    let r3 = s
        .put_record(&w(
            "wall-1",
            "led_wall",
            Some("d-light"),
            r#"{"cols":10,"rows":5}"#,
            Some(2),
        ))
        .unwrap();
    assert_eq!(r3, 3);
    let h = s.record_history("wall-1").unwrap();
    assert_eq!(h.iter().map(|r| r.revision).collect::<Vec<_>>(), [1, 2, 3]);
    assert_eq!(h[0].payload, r#"{"cols":10,"rows":4}"#, "old payload kept");
    assert_eq!(h[1].note, "taller");
    assert_eq!(h[2].owner_dept.as_deref(), Some("d-light"));
    assert_eq!(h[1].base_revision, Some(1));
    drop(s);
    let s = ProjectStore::open(&dir).unwrap();
    assert_eq!(
        s.get_record("wall-1").unwrap().unwrap().revision,
        3,
        "persisted"
    );
}

#[test]
fn stale_writes_and_bad_input_change_nothing() {
    let (_d, mut s) = store();
    s.add_department(&dept("d-a", "audio"), "td").unwrap();
    s.put_record(&w("r1", "task", Some("d-a"), "{}", None))
        .unwrap();
    s.put_record(&w("r1", "task", Some("d-a"), r#"{"v":2}"#, Some(1)))
        .unwrap();
    // two editors started from revision 1: the second is a conflict
    let e = s
        .put_record(&w("r1", "task", Some("d-a"), r#"{"v":"other"}"#, Some(1)))
        .unwrap_err();
    assert_eq!(
        show_err(e),
        WriteError::StaleBase {
            current: 2,
            base: Some(1)
        }
    );
    let e = s
        .put_record(&w("r1", "task", Some("d-a"), "{}", None))
        .unwrap_err();
    assert_eq!(
        show_err(e),
        WriteError::StaleBase {
            current: 2,
            base: None
        }
    );
    assert_eq!(
        s.get_record("r1").unwrap().unwrap().payload,
        r#"{"v":2}"#,
        "nothing overwritten"
    );
    assert_eq!(s.record_history("r1").unwrap().len(), 2);
    type Case<'a> = (SfWrite<'a>, fn(&WriteError) -> bool);
    let cases: Vec<Case> = vec![
        (w("bad id", "task", None, "{}", None), |e| {
            matches!(e, WriteError::BadId(_))
        }),
        (w("n1", "Task", None, "{}", None), |e| {
            matches!(e, WriteError::BadKind(_))
        }),
        (w("n2", "show.info", None, "{}", None), |e| {
            matches!(e, WriteError::ReservedKind(_))
        }),
        (w("n3", "task", Some("nope"), "{}", None), |e| {
            matches!(e, WriteError::UnknownDepartment(_))
        }),
        (w("n4", "task", None, "[1]", None), |e| {
            matches!(e, WriteError::PayloadNotObject)
        }),
        (w("n5", "task", None, "{oops", None), |e| {
            matches!(e, WriteError::PayloadNotObject)
        }),
        (w("n6", "task", None, "{}", Some(1)), |e| {
            matches!(e, WriteError::NewRecordWithBase(_))
        }),
        (
            SfWrite {
                actor: " ",
                ..w("n7", "task", None, "{}", None)
            },
            |e| matches!(e, WriteError::BlankActor),
        ),
        (
            SfWrite {
                source_ref: Some("nocolon"),
                ..w("n8", "task", None, "{}", None)
            },
            |e| matches!(e, WriteError::BadSourceRef(_)),
        ),
    ];
    for (write, check) in cases {
        let e = show_err(s.put_record(&write).unwrap_err());
        assert!(check(&e), "{} -> {e:?}", write.id);
        assert!(
            s.get_record(write.id).unwrap().is_none(),
            "{} left no row",
            write.id
        );
    }
}

#[test]
fn delete_is_a_tombstone_that_keeps_history_and_can_be_restored() {
    let (_d, mut s) = store();
    s.put_record(&w("c1", "note", None, r#"{"t":"keep"}"#, None))
        .unwrap();
    assert_eq!(s.delete_record("c1", 1, "td", "oops").unwrap(), 2);
    assert!(s.list_records(&RecordFilter::default()).unwrap().is_empty());
    let all = s
        .list_records(&RecordFilter {
            include_deleted: true,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(all.len(), 1);
    assert!(all[0].deleted);
    assert_eq!(all[0].payload, r#"{"t":"keep"}"#, "last payload kept");
    assert_eq!(
        show_err(s.delete_record("c1", 2, "td", "").unwrap_err()),
        WriteError::AlreadyDeleted("c1".into())
    );
    assert_eq!(
        show_err(s.delete_record("zz", 1, "td", "").unwrap_err()),
        WriteError::NotFound("zz".into())
    );
    assert!(matches!(
        show_err(s.delete_record("c1", 1, "td", "").unwrap_err()),
        WriteError::AlreadyDeleted(_) | WriteError::StaleBase { .. }
    ));
    let h = s.record_history("c1").unwrap();
    assert!(!h[0].deleted && h[1].deleted);
    assert_eq!(h[1].note, "oops");
    assert_eq!(
        s.put_record(&w("c1", "note", None, r#"{"t":"back"}"#, Some(2)))
            .unwrap(),
        3,
        "restore"
    );
    assert!(!s.get_record("c1").unwrap().unwrap().deleted);
    assert_eq!(s.record_history("c1").unwrap().len(), 3);
    assert_eq!(
        show_err(s.delete_record("show", 1, "td", "").unwrap_err()),
        WriteError::BadId("show".into())
    );
}

#[test]
fn history_and_departments_are_protected_by_the_database() {
    let (dir, mut s) = store();
    s.add_department(&dept("d1", "audio"), "td").unwrap();
    s.put_record(&w("r1", "task", Some("d1"), "{}", None))
        .unwrap();
    drop(s);
    let conn = rusqlite::Connection::open(dir.join("data").join("project.sqlite")).unwrap();
    for sql in [
        "UPDATE sf_record_revision SET note = 'x'",
        "DELETE FROM sf_record_revision",
        "DELETE FROM sf_record",
        "DELETE FROM sf_department",
        "UPDATE sf_record SET payload = 'not json'",
        "INSERT INTO sf_record (id, kind, revision, payload) VALUES ('z','k',1,'[1]')",
        "INSERT INTO sf_record (id, kind, revision, owner_dept, payload) VALUES ('y','k',1,'ghost','{}')",
    ] {
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        assert!(conn.execute(sql, []).is_err(), "{sql} must be refused");
    }
}

#[test]
fn master_summary_counts_authoritative_rows_without_copies() {
    let (_d, mut s) = store();
    assert_eq!(s.master_summary().unwrap(), MasterSummary::default());
    s.add_department(&dept("d-v", "video"), "td").unwrap();
    s.add_department(&dept("d-a", "audio"), "td").unwrap();
    s.put_record(&w("a1", "equipment", Some("d-a"), "{}", None))
        .unwrap();
    s.put_record(&w("a2", "equipment", Some("d-a"), "{}", None))
        .unwrap();
    s.put_record(&w("v1", "led_wall", Some("d-v"), "{}", None))
        .unwrap();
    s.put_record(&w("m1", "milestone", None, "{}", None))
        .unwrap();
    s.put_record(&w("m2", "milestone", None, "{}", None))
        .unwrap();
    s.delete_record("m2", 1, "td", "").unwrap();
    s.create_master(
        &ShowInfo {
            name: "S".into(),
            ..Default::default()
        },
        "td",
    )
    .unwrap();
    let m = s.master_summary().unwrap();
    assert_eq!(
        (m.live_records, m.deleted_records),
        (4, 1),
        "show.info not counted"
    );
    assert_eq!(
        m.by_department,
        vec![
            (Some("d-a".to_string()), 2),
            (Some("d-v".to_string()), 1),
            (None, 1)
        ]
    );
    assert_eq!(
        m.by_kind,
        vec![
            ("equipment".into(), 2),
            ("led_wall".into(), 1),
            ("milestone".into(), 1)
        ]
    );
    let video = s
        .list_records(&RecordFilter {
            owner_dept: Some(Some("d-v")),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(video.len(), 1);
    let master = s
        .list_records(&RecordFilter {
            owner_dept: Some(None),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(master.len(), 1);
    let walls = s
        .list_records(&RecordFilter {
            kind: Some("led_wall"),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(walls[0].id, "v1");
}

#[test]
fn old_projects_migrate_without_touching_existing_data() {
    // A version-16 project (before the show file) must open, gain empty
    // show file tables, and keep its run of show.
    let root = tmp();
    let dir = root.join("p");
    let mut s = ProjectStore::create(&dir).unwrap();
    s.save_show(&ShowRecord {
        cues: vec![("Intro".into(), 1000)],
    })
    .unwrap();
    drop(s);
    let db = dir.join("data").join("project.sqlite");
    let conn = rusqlite::Connection::open(&db).unwrap();
    // Rewind to before the show file: drop every sf_ table, forget 18+.
    let names: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name LIKE 'sf\\_%' ESCAPE '\\'")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    for n in names {
        conn.execute_batch(&format!("DROP TABLE {n};")).unwrap();
    }
    conn.execute_batch(
        "DROP TABLE doc_stamp; DROP TABLE net_routes; DROP TABLE ceiling_height_history; DROP TABLE ceiling_height; DROP TABLE intake_project; DROP TABLE audio_strips; ALTER TABLE light_fixtures DROP COLUMN grp; ALTER TABLE light_fixtures DROP COLUMN plot_x_mm; ALTER TABLE light_fixtures DROP COLUMN plot_y_mm; DROP TABLE gear_list_project; DROP TABLE show_plan; DROP TABLE ip_plan_project; DROP TABLE rack_project; DROP TABLE stock_item_revisions; DROP TABLE stock_items; DROP TABLE show_servers; DROP TABLE rigging_project; DROP TABLE gear_project; DROP TABLE import_staged_rows; DROP TABLE import_batches;
         DROP TABLE equipment_type_revisions; DROP TABLE equipment_types;
         DROP TABLE workspace_drawings;
         ALTER TABLE traced_routes DROP COLUMN drawing_source_id;
         ALTER TABLE shared_runs DROP COLUMN drawing_source_id;
         DROP TABLE cable_departments; DROP TABLE cable_label_template; DROP TABLE cable_id_counter; DROP TABLE cable_id_rule; DROP TABLE cable_sections; ALTER TABLE traced_routes DROP COLUMN section; ALTER TABLE traced_routes DROP COLUMN route_type; ALTER TABLE traced_routes DROP COLUMN department;
         DELETE FROM schema_migrations WHERE version >= 18;",
    )
    .unwrap();
    drop(conn);
    let s = ProjectStore::open(&dir).unwrap();
    assert_eq!(s.schema_version().unwrap(), LATEST_SCHEMA_VERSION);
    const { assert!(LATEST_SCHEMA_VERSION >= 18) };
    assert_eq!(
        s.load_show().unwrap().cues,
        vec![("Intro".to_string(), 1000)]
    );
    assert!(!s.has_master().unwrap(), "nothing is created on open");
    assert!(s.list_departments().unwrap().is_empty());
}
