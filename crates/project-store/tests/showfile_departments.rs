//! Migration 19: configurable departments (ADR-0010 phase 2). Synthetic data only.

use cablepath_project_store::*;
use cablepath_showfile::WriteError;

fn tmp() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-sfd-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn store() -> (std::path::PathBuf, ProjectStore) {
    let dir = tmp().join("p");
    let s = ProjectStore::create(&dir).unwrap();
    (dir, s)
}

fn err(e: StoreError) -> WriteError {
    match e {
        StoreError::ShowFile(w) => w,
        other => panic!("expected a show file error, got {other:?}"),
    }
}

fn custom(id: &str, key: &str, modules: &[&str]) -> SfDepartment {
    SfDepartment {
        id: id.into(),
        key: key.into(),
        name_fr: format!("{key} fr"),
        name_en: format!("{key} en"),
        modules: modules.iter().map(|m| m.to_string()).collect(),
        ..Default::default()
    }
}

fn rec<'a>(id: &'a str, kind: &'a str, owner: &'a str, base: Option<i64>) -> SfWrite<'a> {
    SfWrite {
        id,
        kind,
        owner_dept: Some(owner),
        source_ref: None,
        payload: "{}",
        base_revision: base,
        actor: "tester",
        note: "",
    }
}

#[test]
fn users_create_their_own_department_and_its_modules() {
    let (dir, mut s) = store();
    s.add_department(
        &custom("d-pyro", "pyro", &["effect", "permit", "task"]),
        "td",
    )
    .unwrap();
    let d = s.get_department("d-pyro").unwrap().unwrap();
    assert_eq!(
        (d.revision, d.status.as_str(), d.archived),
        (1, "active", false)
    );
    assert_eq!(d.modules, ["effect", "permit", "task"], "order kept");
    // a record kind no template knows works the same
    s.put_record(&rec("fx1", "effect", "d-pyro", None)).unwrap();
    drop(s);
    let s = ProjectStore::open(&dir).unwrap();
    let ws = s.department_workspace("d-pyro").unwrap().unwrap();
    assert_eq!(
        ws.modules,
        [
            ("effect".into(), 1),
            ("permit".into(), 0),
            ("task".into(), 0)
        ]
    );
    assert_eq!(ws.live_records, 1);
    assert!(ws.other_kinds.is_empty());
    assert_eq!(s.department_workspace("nope").unwrap(), None);
}

#[test]
fn templates_seed_ordinary_rows_and_seeding_twice_is_harmless() {
    let (_d, mut s) = store();
    let made = s
        .seed_templates(&["audio", "video", "power"], "td")
        .unwrap();
    assert_eq!(made, ["dept-audio", "dept-video", "dept-power"]);
    assert!(
        s.seed_templates(&["audio", "video"], "td")
            .unwrap()
            .is_empty(),
        "idempotent"
    );
    let all = s.list_departments().unwrap();
    assert_eq!(all.len(), 3);
    let video = s.get_department("dept-video").unwrap().unwrap();
    assert_eq!(video.name_fr, "Vidéo");
    assert!(video.modules.contains(&"led_wall".to_string()));
    // a template is only a starting point: rename and re-module it
    let mut v = video.clone();
    v.name_en = "Video & Projection".into();
    v.modules = vec!["led_wall".into(), "mapping".into()];
    assert_eq!(s.update_department(&v, 1, "td", "customised").unwrap(), 2);
    assert_eq!(
        s.get_department("dept-video").unwrap().unwrap().modules,
        ["led_wall", "mapping"]
    );
    // unknown template: nothing at all is created
    let before = s.list_departments().unwrap().len();
    let e = s
        .seed_templates(&["lighting", "nonsense"], "td")
        .unwrap_err();
    assert_eq!(err(e), WriteError::UnknownTemplate("nonsense".into()));
    assert_eq!(
        s.list_departments().unwrap().len(),
        before,
        "all or nothing"
    );
}

#[test]
fn edits_keep_a_history_and_stale_edits_are_refused() {
    let (_d, mut s) = store();
    s.add_department(&custom("d1", "audio", &["task"]), "td")
        .unwrap();
    let mut d = s.get_department("d1").unwrap().unwrap();
    d.lead = "Alex".into();
    assert_eq!(
        s.update_department(&d, 1, "td", "lead assigned").unwrap(),
        2
    );
    d.lead = "Sam".into();
    let e = s.update_department(&d, 1, "pm", "stale").unwrap_err();
    assert_eq!(
        err(e),
        WriteError::StaleBase {
            current: 2,
            base: Some(1)
        }
    );
    assert_eq!(
        s.get_department("d1").unwrap().unwrap().lead,
        "Alex",
        "nothing overwritten"
    );
    let h = s.department_history("d1").unwrap();
    assert_eq!(h.len(), 2);
    assert_eq!(
        (h[0].department.lead.as_str(), h[0].note.as_str()),
        ("", "created")
    );
    assert_eq!(
        (h[1].department.lead.as_str(), h[1].actor.as_str()),
        ("Alex", "td")
    );
    assert_eq!(h[1].department.modules, ["task"]);
    // bad input
    let mut bad = d.clone();
    bad.key = "Bad Key".into();
    assert!(matches!(
        err(s.update_department(&bad, 2, "td", "").unwrap_err()),
        WriteError::BadDepartmentKey(_)
    ));
    bad.key = "audio".into();
    bad.modules = vec!["a".into(), "a".into()];
    assert!(matches!(
        err(s.update_department(&bad, 2, "td", "").unwrap_err()),
        WriteError::DuplicateModule(_)
    ));
    bad.modules = vec![];
    bad.name_en = " ".into();
    assert_eq!(
        err(s.update_department(&bad, 2, "td", "").unwrap_err()),
        WriteError::BlankName
    );
    s.add_department(&custom("d2", "video", &[]), "td").unwrap();
    let mut clash = s.get_department("d2").unwrap().unwrap();
    clash.key = "audio".into();
    assert!(matches!(
        err(s.update_department(&clash, 1, "td", "").unwrap_err()),
        WriteError::DuplicateDepartment(_)
    ));
    assert_eq!(
        s.department_history("d1").unwrap().len(),
        2,
        "failed edits left no history"
    );
    assert!(matches!(
        err(s
            .update_department(&custom("ghost", "ghost", &[]), 1, "td", "")
            .unwrap_err()),
        WriteError::UnknownDepartment(_)
    ));
}

#[test]
fn archiving_blocks_new_records_but_keeps_everything_else() {
    let (_d, mut s) = store();
    s.add_department(&custom("d1", "scenic", &["prop"]), "td")
        .unwrap();
    s.put_record(&rec("p1", "prop", "d1", None)).unwrap();
    assert_eq!(
        s.set_department_archived("d1", true, 1, "td", "show over")
            .unwrap(),
        2
    );
    assert!(s.get_department("d1").unwrap().unwrap().archived);
    let e = s.put_record(&rec("p2", "prop", "d1", None)).unwrap_err();
    assert_eq!(err(e), WriteError::DepartmentArchived("d1".into()));
    // the record it already owns stays editable, and moving a record in is refused
    assert_eq!(s.put_record(&rec("p1", "prop", "d1", Some(1))).unwrap(), 2);
    s.put_record(&SfWrite {
        owner_dept: None,
        ..rec("m1", "note", "d1", None)
    })
    .unwrap();
    let e = s.put_record(&rec("m1", "note", "d1", Some(1))).unwrap_err();
    assert_eq!(err(e), WriteError::DepartmentArchived("d1".into()));
    assert_eq!(
        s.department_workspace("d1").unwrap().unwrap().live_records,
        1,
        "records kept"
    );
    // restore
    assert_eq!(
        s.set_department_archived("d1", false, 2, "td", "again")
            .unwrap(),
        3
    );
    s.put_record(&rec("p2", "prop", "d1", None)).unwrap();
    let h = s.department_history("d1").unwrap();
    assert_eq!(
        h.iter().map(|r| r.department.archived).collect::<Vec<_>>(),
        [false, true, false]
    );
    assert!(matches!(
        err(s
            .set_department_archived("d1", true, 1, "td", "")
            .unwrap_err()),
        WriteError::StaleBase { .. }
    ));
}

#[test]
fn department_workspaces_only_count_their_own_records() {
    let (_d, mut s) = store();
    s.seed_templates(&["audio", "lighting"], "td").unwrap();
    s.put_record(&rec("e1", "equipment", "dept-audio", None))
        .unwrap();
    s.put_record(&rec("e2", "equipment", "dept-audio", None))
        .unwrap();
    s.put_record(&rec("odd", "stage_gag", "dept-audio", None))
        .unwrap();
    s.put_record(&rec("f1", "fixture", "dept-lighting", None))
        .unwrap();
    s.delete_record("e2", 1, "td", "dup").unwrap();
    let a = s.department_workspace("dept-audio").unwrap().unwrap();
    assert_eq!(a.live_records, 2);
    assert_eq!(
        a.modules.iter().find(|m| m.0 == "equipment").unwrap().1,
        1,
        "tombstone not counted"
    );
    assert_eq!(
        a.other_kinds,
        [("stage_gag".to_string(), 1)],
        "kinds outside the module list stay visible"
    );
    let l = s.department_workspace("dept-lighting").unwrap().unwrap();
    assert_eq!(l.live_records, 1);
    // the Master sees both through the same rows
    assert_eq!(s.master_summary().unwrap().live_records, 3);
}

#[test]
fn history_and_protections_hold_at_the_database_level() {
    let (dir, mut s) = store();
    s.add_department(&custom("d1", "audio", &[]), "td").unwrap();
    drop(s);
    let conn = rusqlite::Connection::open(dir.join("data").join("project.sqlite")).unwrap();
    conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
    for sql in [
        "UPDATE sf_department_history SET note = 'x'",
        "DELETE FROM sf_department_history",
        "UPDATE sf_department SET modules = 'not json'",
        "UPDATE sf_department SET modules = '{}'",
    ] {
        assert!(conn.execute(sql, []).is_err(), "{sql} must be refused");
    }
}

#[test]
fn a_version_18_project_with_departments_gains_history_at_migration_19() {
    let (dir, s) = store();
    drop(s);
    // Rewind to the released version-18 schema: drop every sf_ table, forget
    // 18 and later, rebuild 18 from its own SQL and put a department in it.
    let db = dir.join("data").join("project.sqlite");
    let conn = rusqlite::Connection::open(&db).unwrap();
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
    // Undo the ADR-0011 migration (22) too: it is not a show-file table.
    conn.execute_batch(
        "DROP TABLE doc_stamp; DROP TABLE net_routes; DROP TABLE ceiling_height_history; DROP TABLE ceiling_height; DROP TABLE intake_project; DROP TABLE audio_strips; ALTER TABLE light_fixtures DROP COLUMN grp; ALTER TABLE light_fixtures DROP COLUMN plot_x_mm; ALTER TABLE light_fixtures DROP COLUMN plot_y_mm; DROP TABLE gear_list_project; DROP TABLE show_plan; DROP TABLE ip_plan_project; DROP TABLE rack_project; DROP TABLE stock_item_revisions; DROP TABLE stock_items; DROP TABLE show_servers; DROP TABLE rigging_project; DROP TABLE gear_project; DROP TABLE import_staged_rows; DROP TABLE import_batches;
         DROP TABLE equipment_type_revisions; DROP TABLE equipment_types;
         DROP TABLE workspace_drawings;
         ALTER TABLE traced_routes DROP COLUMN drawing_source_id;
         ALTER TABLE shared_runs DROP COLUMN drawing_source_id;
         DROP TABLE cable_departments;
         DROP TABLE cable_label_template; DROP TABLE cable_id_counter; DROP TABLE cable_id_rule; DROP TABLE cable_sections; ALTER TABLE traced_routes DROP COLUMN section; ALTER TABLE traced_routes DROP COLUMN route_type; ALTER TABLE traced_routes DROP COLUMN department;",
    )
    .unwrap();
    conn.execute_batch("DELETE FROM schema_migrations WHERE version >= 18;")
        .unwrap();
    conn.execute_batch(migration_sql(18).unwrap()).unwrap();
    conn.execute(
        "INSERT INTO schema_migrations (version, name) VALUES (18, 'show file')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO sf_department (id, key, name_fr, name_en) VALUES ('d1', 'audio', 'Audio', 'Audio')",
        [],
    )
    .unwrap();
    drop(conn);
    let s = ProjectStore::open(&dir).unwrap();
    assert_eq!(s.schema_version().unwrap(), LATEST_SCHEMA_VERSION);
    let d = s.get_department("d1").unwrap().unwrap();
    assert_eq!(
        (d.revision, d.modules.len()),
        (1, 0),
        "modules default to none"
    );
    let h = s.department_history("d1").unwrap();
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].actor, "migration");
}
