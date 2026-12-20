//! Migration 21: references, dependency rules, shared resources and impact
//! (ADR-0010 phase 4). Synthetic data only.

use cablepath_project_store::*;
use cablepath_showfile::WriteError;
use cablepath_showfile::deps::Rule;

fn tmp() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-deps-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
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
        actor: "t",
        note: "",
    }
}

fn err(e: StoreError) -> WriteError {
    match e {
        StoreError::ShowFile(w) => w,
        other => panic!("expected a show file error, got {other:?}"),
    }
}

/// All nine template departments plus the starter rules.
fn show() -> (std::path::PathBuf, ProjectStore) {
    let dir = tmp().join("p");
    let mut s = ProjectStore::create(&dir).unwrap();
    let keys: Vec<&str> = cablepath_showfile::templates()
        .iter()
        .map(|t| t.key)
        .collect();
    s.seed_templates(&keys, "td").unwrap();
    s.seed_rule_templates("td").unwrap();
    (dir, s)
}

#[test]
fn starter_rules_are_ordinary_rows_and_seeding_is_repeatable() {
    let dir = tmp().join("p");
    let mut s = ProjectStore::create(&dir).unwrap();
    assert!(
        s.seed_rule_templates("td").unwrap().is_empty(),
        "no departments, no rules"
    );
    s.seed_templates(&["video", "lighting"], "td").unwrap();
    let made = s.seed_rule_templates("td").unwrap();
    assert_eq!(
        made,
        ["rule-1", "rule-5", "rule-6"],
        "only pairs whose two departments exist"
    );
    assert!(
        s.seed_rule_templates("td").unwrap().is_empty(),
        "repeat is harmless"
    );
    // a user switches one off; history keeps both states
    let r = s
        .list_rules()
        .unwrap()
        .into_iter()
        .find(|r| r.rule.id == "rule-5")
        .unwrap();
    assert!(r.rule.active);
    assert_eq!(
        s.set_rule_active("rule-5", false, r.revision, "td", "not relevant")
            .unwrap(),
        2
    );
    assert!(
        !s.list_rules()
            .unwrap()
            .iter()
            .find(|r| r.rule.id == "rule-5")
            .unwrap()
            .rule
            .active
    );
    assert!(matches!(
        err(s.set_rule_active("rule-5", true, 1, "td", "").unwrap_err()),
        WriteError::StaleBase { current: 2, .. }
    ));
    // seeding again does not switch it back on
    s.seed_rule_templates("td").unwrap();
    assert!(
        !s.list_rules()
            .unwrap()
            .iter()
            .find(|r| r.rule.id == "rule-5")
            .unwrap()
            .rule
            .active
    );
}

#[test]
fn users_add_their_own_rules_with_validation() {
    let (_d, mut s) = show();
    s.add_department(
        &SfDepartment {
            id: "d-pyro".into(),
            key: "pyro".into(),
            name_fr: "Pyro".into(),
            name_en: "Pyro".into(),
            ..Default::default()
        },
        "td",
    )
    .unwrap();
    let mine = Rule {
        id: "mine-1".into(),
        from_dept: "d-pyro".into(),
        from_kind: "effect".into(),
        field: Some("height_m".into()),
        to_dept: "dept-staging_rigging".into(),
        note: "Effect height may clear the truss".into(),
        active: true,
    };
    s.add_rule(&mine, "td").unwrap();
    assert!(s.add_rule(&mine, "td").is_err(), "duplicate id");
    let mut bad = mine.clone();
    bad.id = "mine-2".into();
    bad.to_dept = "d-ghost".into();
    assert_eq!(
        err(s.add_rule(&bad, "td").unwrap_err()),
        WriteError::UnknownDepartment("d-ghost".into())
    );
    bad.to_dept = bad.from_dept.clone();
    assert!(s.add_rule(&bad, "td").is_err(), "no self dependency");
    assert!(
        s.list_rules()
            .unwrap()
            .iter()
            .any(|r| r.rule.id == "mine-1")
    );
}

#[test]
fn the_led_wall_example_flags_who_may_be_affected() {
    let (_d, mut s) = show();
    s.put_record(&w(
        "wall-1",
        "led_wall",
        Some("dept-video"),
        r#"{"cols":10,"rows":4,"name":"Main"}"#,
        None,
    ))
    .unwrap();
    // creation: the whole record is new, every rule for led_wall fires
    let i = s.impact_of("wall-1", 1).unwrap();
    assert!(i.whole_record);
    assert_eq!(
        i.departments,
        [
            "dept-audio",
            "dept-lighting",
            "dept-power",
            "dept-staging_rigging"
        ],
        "audio, lighting, power and staging may be affected; the owner is not listed"
    );
    // renaming only: rules without a field still fire (any change)
    s.put_record(&w(
        "wall-1",
        "led_wall",
        Some("dept-video"),
        r#"{"cols":10,"rows":4,"name":"Main wall"}"#,
        Some(1),
    ))
    .unwrap();
    let i = s.impact_of_latest("wall-1").unwrap();
    assert_eq!(
        (i.whole_record, i.changed_fields.as_slice()),
        (false, ["name".to_string()].as_slice())
    );
    assert_eq!(i.rules.len(), 4);
    // a rule scoped to one field fires only for that field
    s.add_rule(
        &Rule {
            id: "u-1".into(),
            from_dept: "dept-video".into(),
            from_kind: "led_wall".into(),
            field: Some("rows".into()),
            to_dept: "dept-communications".into(),
            note: "Taller wall: re-check comms drops".into(),
            active: true,
        },
        "td",
    )
    .unwrap();
    assert!(
        !s.impact_of_latest("wall-1")
            .unwrap()
            .departments
            .contains(&"dept-communications".to_string())
    );
    s.put_record(&w(
        "wall-1",
        "led_wall",
        Some("dept-video"),
        r#"{"cols":10,"rows":5,"name":"Main wall"}"#,
        Some(2),
    ))
    .unwrap();
    let i = s.impact_of_latest("wall-1").unwrap();
    assert_eq!(i.changed_fields, ["rows"]);
    assert!(i.departments.contains(&"dept-communications".to_string()));
    assert!(
        i.rules
            .iter()
            .any(|r| r.rule_id == "u-1" && r.note.contains("comms"))
    );
    // a switched-off rule no longer fires
    let r1 = s
        .list_rules()
        .unwrap()
        .into_iter()
        .find(|r| r.rule.id == "rule-3")
        .unwrap();
    s.set_rule_active("rule-3", false, r1.revision, "td", "")
        .unwrap();
    assert!(
        !s.impact_of_latest("wall-1")
            .unwrap()
            .departments
            .contains(&"dept-power".to_string())
    );
    // other kinds and unowned records match nothing
    s.put_record(&w("n1", "note", Some("dept-video"), "{}", None))
        .unwrap();
    assert!(s.impact_of_latest("n1").unwrap().rules.is_empty());
    s.put_record(&w("m1", "led_wall", None, "{}", None))
        .unwrap();
    assert!(s.impact_of_latest("m1").unwrap().departments.is_empty());
    assert_eq!(
        err(s.impact_of("zz", 1).unwrap_err()),
        WriteError::NotFound("zz revision 1".into())
    );
    assert!(s.impact_of("wall-1", 99).is_err());
}

#[test]
fn deleting_a_record_is_a_whole_change() {
    let (_d, mut s) = show();
    s.put_record(&w(
        "wall-1",
        "led_wall",
        Some("dept-video"),
        r#"{"rows":4}"#,
        None,
    ))
    .unwrap();
    s.delete_record("wall-1", 1, "td", "removed").unwrap();
    let i = s.impact_of_latest("wall-1").unwrap();
    assert!(i.whole_record, "a tombstone changes every field");
    assert!(i.departments.contains(&"dept-lighting".to_string()));
}

#[test]
fn references_link_records_across_departments() {
    let (_d, mut s) = show();
    s.put_record(&w(
        "truss-1",
        "truss",
        Some("dept-staging_rigging"),
        r#"{"load_kg":500}"#,
        None,
    ))
    .unwrap();
    s.put_record(&w("spk-1", "equipment", Some("dept-audio"), "{}", None))
        .unwrap();
    s.put_record(&w("wall-1", "led_wall", Some("dept-video"), "{}", None))
        .unwrap();
    let a = s
        .add_ref("spk-1", "truss-1", "mounted_on", "audio-head")
        .unwrap();
    s.add_ref("wall-1", "truss-1", "mounted_on", "video-head")
        .unwrap();
    assert!(
        s.add_ref("spk-1", "truss-1", "mounted_on", "x").is_err(),
        "no duplicate active reference"
    );
    assert!(
        s.add_ref("spk-1", "spk-1", "uses", "x").is_err(),
        "no self reference"
    );
    assert_eq!(
        err(s.add_ref("spk-1", "ghost", "uses", "x").unwrap_err()),
        WriteError::NotFound("ghost".into())
    );
    assert!(s.add_ref("spk-1", "truss-1", "Bad", "x").is_err());
    assert_eq!(s.list_refs(Some("truss-1")).unwrap().len(), 2);
    assert_eq!(s.list_refs(Some("spk-1")).unwrap().len(), 1);
    // the shared resource view: the truss is used by two other departments
    let sr = s.shared_resources().unwrap();
    assert_eq!(sr.len(), 1);
    assert_eq!(
        (sr[0].record_id.as_str(), sr[0].owner_dept.as_deref()),
        ("truss-1", Some("dept-staging_rigging"))
    );
    assert_eq!(sr[0].used_by.len(), 2);
    // changing the truss flags every department that depends on it
    s.put_record(&w(
        "truss-1",
        "truss",
        Some("dept-staging_rigging"),
        r#"{"load_kg":300}"#,
        Some(1),
    ))
    .unwrap();
    let i = s.impact_of_latest("truss-1").unwrap();
    assert_eq!(i.referencing.len(), 2);
    assert!(
        i.departments.contains(&"dept-audio".to_string())
            && i.departments.contains(&"dept-video".to_string())
    );
    // a reference between records of one department is not a shared resource
    s.put_record(&w("spk-2", "equipment", Some("dept-audio"), "{}", None))
        .unwrap();
    s.add_ref("spk-2", "spk-1", "uses", "x").unwrap();
    assert_eq!(s.shared_resources().unwrap().len(), 1);
    // removing keeps the row out of the active list
    s.remove_ref(a, "audio-head").unwrap();
    assert_eq!(s.list_refs(Some("truss-1")).unwrap().len(), 1);
    assert!(s.remove_ref(a, "audio-head").is_err(), "already removed");
    s.add_ref("spk-1", "truss-1", "mounted_on", "audio-head")
        .unwrap();
}

#[test]
fn deleting_what_others_depend_on_stays_visible() {
    let (_d, mut s) = show();
    s.put_record(&w(
        "truss-1",
        "truss",
        Some("dept-staging_rigging"),
        "{}",
        None,
    ))
    .unwrap();
    s.put_record(&w("spk-1", "equipment", Some("dept-audio"), "{}", None))
        .unwrap();
    let r = s.add_ref("spk-1", "truss-1", "mounted_on", "t").unwrap();
    assert!(s.unresolved_refs().unwrap().is_empty());
    s.delete_record("truss-1", 1, "td", "").unwrap();
    let u = s.unresolved_refs().unwrap();
    assert_eq!((u[0].ref_id, u[0].why.as_str()), (r, "target_deleted"));
    assert!(
        s.shared_resources().unwrap().is_empty(),
        "a deleted resource is not shared any more"
    );
    assert!(
        s.add_ref("spk-1", "truss-1", "uses", "t").is_err(),
        "no new reference to a deleted record"
    );
    // restoring the record resolves it again
    s.put_record(&w(
        "truss-1",
        "truss",
        Some("dept-staging_rigging"),
        "{}",
        Some(2),
    ))
    .unwrap();
    assert!(s.unresolved_refs().unwrap().is_empty());
}

#[test]
fn nothing_about_dependencies_can_be_erased() {
    let (dir, mut s) = show();
    s.put_record(&w("a", "equipment", Some("dept-audio"), "{}", None))
        .unwrap();
    s.put_record(&w("b", "equipment", Some("dept-audio"), "{}", None))
        .unwrap();
    s.add_ref("a", "b", "uses", "t").unwrap();
    drop(s);
    let conn = rusqlite::Connection::open(dir.join("data").join("project.sqlite")).unwrap();
    conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
    for sql in [
        "DELETE FROM sf_ref",
        "DELETE FROM sf_dependency_rule",
        "UPDATE sf_dependency_rule_history SET note = 'x'",
        "DELETE FROM sf_dependency_rule_history",
        "INSERT INTO sf_ref (from_record, to_record, role, created_by) VALUES ('a','a','uses','t')",
    ] {
        assert!(conn.execute(sql, []).is_err(), "{sql} must be refused");
    }
}
