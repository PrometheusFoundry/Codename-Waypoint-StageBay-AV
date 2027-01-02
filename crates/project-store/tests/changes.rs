//! Migration 24: changes, notifications and acknowledgements (ADR-0010
//! phase 6). Synthetic data only.

use cablepath_project_store::*;
use cablepath_showfile::WriteError;

fn tmp() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-chg-{}-{}",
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
    owner: &'a str,
    payload: &'a str,
    base: Option<i64>,
) -> SfWrite<'a> {
    SfWrite {
        id,
        kind,
        owner_dept: Some(owner),
        source_ref: None,
        payload,
        base_revision: base,
        actor: "video-head",
        note: "",
    }
}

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
fn the_led_wall_change_notifies_each_affected_department() {
    let (_d, mut s) = show();
    s.put_record(&w(
        "wall-1",
        "led_wall",
        "dept-video",
        r#"{"cols":10,"rows":4}"#,
        None,
    ))
    .unwrap();
    let made = s.raise_pending_changes("td").unwrap();
    assert_eq!(made.len(), 1);
    let c = &s.list_changes(None, false).unwrap()[0];
    assert_eq!(
        (c.record_id.as_str(), c.revision, c.whole_record),
        ("wall-1", 1, true)
    );
    assert_eq!(c.changed_by, "video-head");
    let depts: Vec<_> = c.notifications.iter().map(|n| n.dept_id.as_str()).collect();
    assert_eq!(
        depts,
        [
            "dept-audio",
            "dept-lighting",
            "dept-power",
            "dept-staging_rigging"
        ]
    );
    assert!(c.notifications.iter().all(|n| n.status == "open"));
    assert_eq!(c.notifications[1].via, "rule:rule-1");
    // the video department (owner) is not notified of its own change
    assert!(!depts.contains(&"dept-video"));
    // an edit raises a second change with the fields that changed
    s.put_record(&w(
        "wall-1",
        "led_wall",
        "dept-video",
        r#"{"cols":10,"rows":5}"#,
        Some(1),
    ))
    .unwrap();
    assert_eq!(s.raise_pending_changes("td").unwrap().len(), 1);
    let all = s.list_changes(None, false).unwrap();
    assert_eq!(all.len(), 2);
    assert_eq!(
        (
            all[1].revision,
            all[1].changed_fields.as_slice(),
            all[1].whole_record
        ),
        (2, ["rows".to_string()].as_slice(), false)
    );
    // sweeping again with nothing new raises nothing
    assert!(s.raise_pending_changes("td").unwrap().is_empty());
    assert_eq!(s.list_changes(None, false).unwrap().len(), 2);
}

#[test]
fn departments_close_their_notifications_once_and_the_rest_stay_open() {
    let (_d, mut s) = show();
    s.put_record(&w(
        "wall-1",
        "led_wall",
        "dept-video",
        r#"{"rows":4}"#,
        None,
    ))
    .unwrap();
    s.raise_pending_changes("td").unwrap();
    let c = &s.list_changes(None, false).unwrap()[0];
    let light = c
        .notifications
        .iter()
        .find(|n| n.dept_id == "dept-lighting")
        .unwrap()
        .id;
    let power = c
        .notifications
        .iter()
        .find(|n| n.dept_id == "dept-power")
        .unwrap()
        .id;
    assert_eq!(s.coordination_summary().unwrap().open_total, 4);
    s.acknowledge(light, Outcome::Acknowledged, "light-head", "plot updated")
        .unwrap();
    s.acknowledge(power, Outcome::NoImpact, "power-head", "same feed")
        .unwrap();
    let sum = s.coordination_summary().unwrap();
    assert_eq!(sum.open_total, 2);
    assert_eq!(
        sum.by_department,
        [
            ("dept-audio".to_string(), 1),
            ("dept-staging_rigging".to_string(), 1)
        ]
    );
    let c = &s.list_changes(None, false).unwrap()[0];
    let n = c.notifications.iter().find(|n| n.id == light).unwrap();
    assert_eq!(
        (n.status.as_str(), n.ack_by.as_deref(), n.ack_note.as_str()),
        ("acknowledged", Some("light-head"), "plot updated")
    );
    assert_eq!(
        c.notifications
            .iter()
            .find(|n| n.id == power)
            .unwrap()
            .status,
        "no_impact"
    );
    // views per department and open-only
    assert_eq!(
        s.list_changes(Some("dept-lighting"), true).unwrap().len(),
        0,
        "lighting has closed its notification"
    );
    assert_eq!(
        s.list_changes(Some("dept-lighting"), false).unwrap().len(),
        1
    );
    assert_eq!(s.list_changes(Some("dept-audio"), true).unwrap().len(), 1);
    assert_eq!(
        s.list_changes(None, true).unwrap().len(),
        1,
        "still open for audio and staging"
    );
    assert_eq!(
        s.list_changes(Some("dept-video"), false).unwrap().len(),
        0,
        "the owner is not notified"
    );
    // closed once; unknown ids refused; actor required
    assert!(matches!(
        s.acknowledge(light, Outcome::NoImpact, "x", "")
            .unwrap_err(),
        StoreError::ShowFile(WriteError::BadId(_))
    ));
    assert!(matches!(
        s.acknowledge(9999, Outcome::Acknowledged, "x", "")
            .unwrap_err(),
        StoreError::ShowFile(WriteError::NotFound(_))
    ));
    assert!(
        s.acknowledge(power, Outcome::Acknowledged, " ", "")
            .is_err()
    );
    let audio = s.list_changes(None, false).unwrap()[0].notifications[0].id;
    s.acknowledge(audio, Outcome::Acknowledged, "audio-head", "")
        .unwrap();
    let staging = s.list_changes(None, false).unwrap()[0]
        .notifications
        .iter()
        .find(|n| n.dept_id == "dept-staging_rigging")
        .unwrap()
        .id;
    s.acknowledge(staging, Outcome::Acknowledged, "rig-head", "")
        .unwrap();
    assert_eq!(s.coordination_summary().unwrap().open_total, 0);
    assert!(s.list_changes(None, true).unwrap().is_empty());
}

#[test]
fn references_notify_the_departments_that_depend_on_a_record() {
    let (_d, mut s) = show();
    s.put_record(&w(
        "truss-1",
        "truss",
        "dept-staging_rigging",
        r#"{"load_kg":500}"#,
        None,
    ))
    .unwrap();
    s.put_record(&w("spk-1", "equipment", "dept-audio", "{}", None))
        .unwrap();
    s.add_ref("spk-1", "truss-1", "mounted_on", "audio-head")
        .unwrap();
    s.raise_pending_changes("td").unwrap(); // creation sweep
    let before = s.list_changes(None, false).unwrap().len();
    s.put_record(&w(
        "truss-1",
        "truss",
        "dept-staging_rigging",
        r#"{"load_kg":300}"#,
        Some(1),
    ))
    .unwrap();
    s.raise_pending_changes("td").unwrap();
    let all = s.list_changes(None, false).unwrap();
    let c = all.last().unwrap();
    assert_eq!(all.len(), before + 1);
    assert_eq!(c.record_id, "truss-1");
    let audio = c
        .notifications
        .iter()
        .find(|n| n.dept_id == "dept-audio")
        .unwrap();
    assert_eq!(audio.via, "ref:spk-1");
}

#[test]
fn a_change_with_nobody_to_notify_leaves_no_noise_and_a_later_rule_does_not_rewrite_history() {
    let (_d, mut s) = show();
    s.put_record(&w("n1", "note", "dept-video", "{}", None))
        .unwrap();
    assert!(s.raise_pending_changes("td").unwrap().is_empty());
    assert!(s.list_changes(None, false).unwrap().is_empty());
    // a rule added afterwards applies from the next revision on
    s.add_rule(
        &cablepath_showfile::deps::Rule {
            id: "u-1".into(),
            from_dept: "dept-video".into(),
            from_kind: "note".into(),
            field: None,
            to_dept: "dept-audio".into(),
            note: "".into(),
            active: true,
        },
        "td",
    )
    .unwrap();
    assert!(
        s.raise_pending_changes("td").unwrap().is_empty(),
        "already swept"
    );
    s.put_record(&w("n1", "note", "dept-video", r#"{"a":1}"#, Some(1)))
        .unwrap();
    assert_eq!(s.raise_pending_changes("td").unwrap().len(), 1);
}

#[test]
fn imported_revisions_raise_changes_too() {
    // A department sends changes by package; the Master's sweep notifies the others.
    let root = tmp();
    let mut m = ProjectStore::create(&root.join("m")).unwrap();
    m.seed_templates(&["video", "lighting"], "td").unwrap();
    m.seed_rule_templates("td").unwrap();
    m.put_record(&w(
        "wall-1",
        "led_wall",
        "dept-video",
        r#"{"rows":4}"#,
        None,
    ))
    .unwrap();
    m.raise_pending_changes("td").unwrap();
    let mut d = ProjectStore::create(&root.join("d")).unwrap();
    let snap = m
        .export_package(
            "dept-video",
            cablepath_showfile::package::PackageKind::Snapshot,
            "td",
        )
        .unwrap();
    d.apply_package(&snap, "aaaaaaaa", "vh").unwrap();
    d.put_record(&w(
        "wall-1",
        "led_wall",
        "dept-video",
        r#"{"rows":6}"#,
        Some(1),
    ))
    .unwrap();
    let ch = d
        .export_package(
            "dept-video",
            cablepath_showfile::package::PackageKind::Changes,
            "vh",
        )
        .unwrap();
    m.apply_package(&ch, "bbbbbbbb", "td").unwrap();
    let made = m.raise_pending_changes("td").unwrap();
    assert_eq!(made.len(), 1);
    let c = m.list_changes(Some("dept-lighting"), true).unwrap();
    assert_eq!(
        (c[0].record_id.as_str(), c[0].changed_fields.as_slice()),
        ("wall-1", ["rows".to_string()].as_slice())
    );
}

#[test]
fn history_before_the_migration_does_not_flood_notifications() {
    let (dir, mut s) = show();
    s.put_record(&w("wall-1", "led_wall", "dept-video", "{}", None))
        .unwrap();
    drop(s);
    let db = dir.join("data").join("project.sqlite");
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.execute_batch(
        "DROP TABLE sf_checkout_log; DROP TABLE doc_stamp; DROP TABLE net_routes; DROP TABLE ceiling_height_history; DROP TABLE ceiling_height; DROP TABLE intake_project; DROP TABLE audio_strips; ALTER TABLE light_fixtures DROP COLUMN grp; ALTER TABLE light_fixtures DROP COLUMN plot_x_mm; ALTER TABLE light_fixtures DROP COLUMN plot_y_mm; DROP TABLE gear_list_project; DROP TABLE show_plan; DROP TABLE ip_plan_project; DROP TABLE rack_project; DROP TABLE stock_item_revisions; DROP TABLE stock_items; DROP TABLE show_servers; DROP TABLE rigging_project; DROP TABLE gear_project; DROP TABLE import_staged_rows; DROP TABLE import_batches; DROP TABLE equipment_type_revisions; DROP TABLE equipment_types;
         DROP TABLE sf_grant; DROP TABLE sf_change_cursor; DROP TABLE sf_notification; DROP TABLE sf_change;
         DROP TABLE cable_sections; ALTER TABLE traced_routes DROP COLUMN section; DROP TABLE cable_departments; DROP TABLE cable_label_template; DROP TABLE cable_id_counter; DROP TABLE cable_id_rule; ALTER TABLE traced_routes DROP COLUMN route_type; ALTER TABLE traced_routes DROP COLUMN department;
         DELETE FROM schema_migrations WHERE version >= 24;",
    )
    .unwrap();
    drop(conn);
    let mut s = ProjectStore::open(&dir).unwrap();
    assert!(
        s.raise_pending_changes("td").unwrap().is_empty(),
        "old revisions are not swept"
    );
    s.put_record(&w(
        "wall-1",
        "led_wall",
        "dept-video",
        r#"{"a":1}"#,
        Some(1),
    ))
    .unwrap();
    assert_eq!(s.raise_pending_changes("td").unwrap().len(), 1);
}

#[test]
fn the_change_log_cannot_be_rewritten() {
    let (dir, mut s) = show();
    s.put_record(&w("wall-1", "led_wall", "dept-video", "{}", None))
        .unwrap();
    s.raise_pending_changes("td").unwrap();
    drop(s);
    let conn = rusqlite::Connection::open(dir.join("data").join("project.sqlite")).unwrap();
    conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
    for sql in [
        "UPDATE sf_change SET kind = 'x'",
        "DELETE FROM sf_change",
        "DELETE FROM sf_notification",
        "UPDATE sf_notification SET dept_id = 'dept-power'",
        "UPDATE sf_notification SET status = 'open'",
        "UPDATE sf_notification SET status = 'bogus'",
    ] {
        assert!(conn.execute(sql, []).is_err(), "{sql} must be refused");
    }
    // closing is the one allowed update, and only once
    conn.execute(
        "UPDATE sf_notification SET status = 'acknowledged', ack_by = 'x' WHERE id = 1",
        [],
    )
    .unwrap();
    assert!(
        conn.execute(
            "UPDATE sf_notification SET ack_note = 'edited' WHERE id = 1",
            []
        )
        .is_err()
    );
}
