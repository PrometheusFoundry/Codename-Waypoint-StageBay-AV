//! Department packages (ADR-0010 phase 3): a Master and a department project
//! exchange files. Synthetic data only.

use cablepath_project_store::*;
use cablepath_showfile::WriteError;
use cablepath_showfile::package::{Action, ConflictReason, PackageKind};
use std::path::PathBuf;

fn tmp() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-sync-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn rec<'a>(id: &'a str, kind: &'a str, payload: &'a str, base: Option<i64>) -> SfWrite<'a> {
    SfWrite {
        id,
        kind,
        owner_dept: Some("dept-video"),
        source_ref: None,
        payload,
        base_revision: base,
        actor: "head",
        note: "",
    }
}

/// A Master with a Video department and two records.
fn master(root: &std::path::Path) -> ProjectStore {
    let mut m = ProjectStore::create(&root.join("master")).unwrap();
    m.seed_templates(&["video"], "td").unwrap();
    m.put_record(&rec("wall-1", "led_wall", r#"{"cols":10}"#, None))
        .unwrap();
    m.put_record(&rec("wall-1", "led_wall", r#"{"cols":12}"#, Some(1)))
        .unwrap();
    m.put_record(&rec("note-1", "note", r#"{"t":"hi"}"#, None))
        .unwrap();
    m
}

/// Master to department over a real package file.
fn send_snapshot(
    root: &std::path::Path,
    m: &ProjectStore,
    d: &mut ProjectStore,
    name: &str,
) -> SyncReport {
    let pkg = m
        .export_package("dept-video", PackageKind::Snapshot, "td")
        .unwrap();
    let file = root.join(format!("{name}.{PACKAGE_EXT}"));
    let sha = write_package_file(&file, &pkg).unwrap();
    let (back, sha2) = read_package_file(&file).unwrap();
    assert_eq!(sha, sha2);
    d.apply_package(&back, &sha2, "video-head").unwrap()
}

fn send_changes(
    root: &std::path::Path,
    d: &ProjectStore,
    m: &mut ProjectStore,
    name: &str,
) -> SyncReport {
    let pkg = d
        .export_package("dept-video", PackageKind::Changes, "video-head")
        .unwrap();
    let file = root.join(format!("{name}.{PACKAGE_EXT}"));
    write_package_file(&file, &pkg).unwrap();
    let (back, sha2) = read_package_file(&file).unwrap();
    m.apply_package(&back, &sha2, "td").unwrap()
}

fn err(e: StoreError) -> WriteError {
    match e {
        StoreError::ShowFile(w) => w,
        other => panic!("expected a show file error, got {other:?}"),
    }
}

#[test]
fn snapshot_bootstraps_a_department_project_and_is_idempotent() {
    let root = tmp();
    let m = master(&root);
    let mut d = ProjectStore::create(&root.join("dept")).unwrap();
    let r = send_snapshot(&root, &m, &mut d, "snap1");
    assert_eq!(r.created, ["wall-1", "note-1"]);
    let dept = d.get_department("dept-video").unwrap().unwrap();
    assert_eq!(
        (
            dept.name_fr.as_str(),
            dept.modules.contains(&"led_wall".to_string())
        ),
        ("Vidéo", true)
    );
    let w = d.get_record("wall-1").unwrap().unwrap();
    assert_eq!(
        (w.revision, w.payload.as_str()),
        (2, r#"{"cols":12}"#),
        "revision numbers kept"
    );
    assert_eq!(d.record_history("wall-1").unwrap()[0].revision, 2);
    // importing the same snapshot again changes nothing
    let again = send_snapshot(&root, &m, &mut d, "snap1b");
    assert_eq!(
        (
            again.created.len(),
            again.fast_forwarded.len(),
            again.noop,
            again.conflicts.len()
        ),
        (0, 0, 2, 0)
    );
    assert_eq!(d.get_record("wall-1").unwrap().unwrap().revision, 2);
    assert_eq!(d.sync_log().unwrap().len(), 2, "every import is logged");
}

#[test]
fn department_changes_fast_forward_into_the_master_with_history() {
    let root = tmp();
    let mut m = master(&root);
    let mut d = ProjectStore::create(&root.join("dept")).unwrap();
    send_snapshot(&root, &m, &mut d, "snap");
    // the department works offline
    d.put_record(&rec("wall-1", "led_wall", r#"{"cols":14}"#, Some(2)))
        .unwrap();
    d.put_record(&rec("wall-1", "led_wall", r#"{"cols":16}"#, Some(3)))
        .unwrap();
    d.put_record(&rec("cam-1", "camera", r#"{"m":"x"}"#, None))
        .unwrap();
    d.delete_record("note-1", 1, "video-head", "obsolete")
        .unwrap();
    let pkg = d
        .export_package("dept-video", PackageKind::Changes, "video-head")
        .unwrap();
    let ids: Vec<_> = pkg
        .items
        .iter()
        .map(|i| (i.id.as_str(), i.base, i.revs.len()))
        .collect();
    assert_eq!(
        ids,
        [
            ("wall-1", Some(2), 2),
            ("note-1", Some(1), 1),
            ("cam-1", None, 1)
        ]
    );
    // preview writes nothing
    let pv = m.preview_package(&pkg).unwrap();
    assert!(
        pv.iter()
            .all(|p| matches!(p.action, Action::FastForward | Action::Create))
    );
    assert_eq!(m.get_record("wall-1").unwrap().unwrap().revision, 2);
    let r = send_changes(&root, &d, &mut m, "chg1");
    assert_eq!(
        (
            r.created.as_slice(),
            r.fast_forwarded.len(),
            r.conflicts.len()
        ),
        (&["cam-1".to_string()][..], 2, 0)
    );
    let w = m.get_record("wall-1").unwrap().unwrap();
    assert_eq!((w.revision, w.payload.as_str()), (4, r#"{"cols":16}"#));
    let h = m.record_history("wall-1").unwrap();
    assert_eq!(
        h.iter().map(|r| r.revision).collect::<Vec<_>>(),
        [1, 2, 3, 4],
        "nothing lost"
    );
    assert_eq!(h[3].actor, "head");
    assert!(h[3].note.starts_with("[paquet "));
    assert!(
        m.get_record("note-1").unwrap().unwrap().deleted,
        "tombstone arrives as a tombstone"
    );
    assert_eq!(
        m.get_record("cam-1")
            .unwrap()
            .unwrap()
            .owner_dept
            .as_deref(),
        Some("dept-video")
    );
    // the same package again is harmless
    let again = send_changes(&root, &d, &mut m, "chg1b");
    assert_eq!(
        (
            again.created.len(),
            again.fast_forwarded.len(),
            again.conflicts.len()
        ),
        (0, 0, 0)
    );
    assert_eq!(m.get_record("wall-1").unwrap().unwrap().revision, 4);
}

#[test]
fn re_exporting_after_more_edits_is_not_a_false_conflict() {
    let root = tmp();
    let mut m = master(&root);
    let mut d = ProjectStore::create(&root.join("dept")).unwrap();
    send_snapshot(&root, &m, &mut d, "snap");
    d.put_record(&rec("wall-1", "led_wall", r#"{"cols":14}"#, Some(2)))
        .unwrap();
    send_changes(&root, &d, &mut m, "chg1");
    // more work, then another export that still starts from the old baseline
    d.put_record(&rec("wall-1", "led_wall", r#"{"cols":15}"#, Some(3)))
        .unwrap();
    let r = send_changes(&root, &d, &mut m, "chg2");
    assert_eq!(
        (r.fast_forwarded.as_slice(), r.conflicts.len()),
        (&["wall-1".to_string()][..], 0)
    );
    let w = m.get_record("wall-1").unwrap().unwrap();
    assert_eq!((w.revision, w.payload.as_str()), (4, r#"{"cols":15}"#));
}

#[test]
fn diverging_edits_become_a_conflict_and_nothing_is_overwritten() {
    let root = tmp();
    let mut m = master(&root);
    let mut d = ProjectStore::create(&root.join("dept")).unwrap();
    send_snapshot(&root, &m, &mut d, "snap");
    // both sides edit revision 2
    m.put_record(&SfWrite {
        actor: "td",
        ..rec("wall-1", "led_wall", r#"{"cols":20}"#, Some(2))
    })
    .unwrap();
    d.put_record(&rec("wall-1", "led_wall", r#"{"cols":14}"#, Some(2)))
        .unwrap();
    let r = send_changes(&root, &d, &mut m, "chg");
    assert_eq!((r.fast_forwarded.len(), r.conflicts.len()), (0, 1));
    let w = m.get_record("wall-1").unwrap().unwrap();
    assert_eq!(
        (w.revision, w.payload.as_str()),
        (3, r#"{"cols":20}"#),
        "master version untouched"
    );
    let open = m.list_conflicts(true).unwrap();
    assert_eq!(open.len(), 1);
    assert_eq!(
        (
            open[0].record_id.as_str(),
            open[0].local_revision,
            open[0].status.as_str()
        ),
        ("wall-1", Some(3), "open")
    );
    assert_eq!(
        open[0].reason,
        ConflictReason::Diverged {
            local: 3,
            base: Some(2)
        }
        .code()
    );
    assert_eq!(
        open[0].theirs.revs[0].payload, r#"{"cols":14}"#,
        "their version is kept"
    );
    // re-importing the same package does not pile up duplicates
    let pkg = d
        .export_package("dept-video", PackageKind::Changes, "video-head")
        .unwrap();
    let sha_file = root.join("again.stagebay-dept");
    let sha = write_package_file(&sha_file, &pkg).unwrap();
    let (_, sha_read) = read_package_file(&sha_file).unwrap();
    assert_eq!(sha, sha_read);
    let log_before = m.sync_log().unwrap().len();
    let r2 = m.apply_package(&pkg, &sha_read, "td").unwrap();
    assert!(
        r2.conflicts.is_empty(),
        "same package, same conflict: stored once"
    );
    assert_eq!(m.list_conflicts(true).unwrap().len(), 1);
    assert_eq!(m.sync_log().unwrap().len(), log_before + 1);
    // resolve: take theirs as a NEW revision on top
    let id = open[0].id;
    m.resolve_conflict(id, Resolution::TakeTheirs, "td")
        .unwrap();
    let w = m.get_record("wall-1").unwrap().unwrap();
    assert_eq!((w.revision, w.payload.as_str()), (4, r#"{"cols":14}"#));
    let h = m.record_history("wall-1").unwrap();
    assert_eq!(
        h[2].payload, r#"{"cols":20}"#,
        "the master's version stays in history"
    );
    assert!(h[3].note.contains("conflit"));
    let all = m.list_conflicts(false).unwrap();
    assert_eq!(
        (all[0].status.as_str(), all[0].resolved_by.as_deref()),
        ("took_theirs", Some("td"))
    );
    assert_eq!(
        err(m
            .resolve_conflict(id, Resolution::KeepLocal, "td")
            .unwrap_err()),
        WriteError::NotFound(format!("open conflict {id}")),
        "a conflict is resolved once"
    );
}

#[test]
fn keep_local_closes_the_conflict_without_touching_the_record() {
    let root = tmp();
    let mut m = master(&root);
    let mut d = ProjectStore::create(&root.join("dept")).unwrap();
    send_snapshot(&root, &m, &mut d, "snap");
    m.put_record(&SfWrite {
        actor: "td",
        ..rec("wall-1", "led_wall", r#"{"cols":20}"#, Some(2))
    })
    .unwrap();
    d.put_record(&rec("wall-1", "led_wall", r#"{"cols":14}"#, Some(2)))
        .unwrap();
    send_changes(&root, &d, &mut m, "chg");
    let id = m.list_conflicts(true).unwrap()[0].id;
    m.resolve_conflict(id, Resolution::KeepLocal, "td").unwrap();
    assert_eq!(m.get_record("wall-1").unwrap().unwrap().revision, 3);
    assert!(m.list_conflicts(true).unwrap().is_empty());
    assert_eq!(m.list_conflicts(false).unwrap()[0].status, "kept_local");
}

#[test]
fn refreshing_a_department_keeps_its_own_edits_safe() {
    let root = tmp();
    let mut m = master(&root);
    let mut d = ProjectStore::create(&root.join("dept")).unwrap();
    send_snapshot(&root, &m, &mut d, "snap");
    // master moves wall-1 and note-1; the department only edits wall-1
    m.put_record(&SfWrite {
        actor: "td",
        ..rec("wall-1", "led_wall", r#"{"cols":20}"#, Some(2))
    })
    .unwrap();
    m.put_record(&SfWrite {
        actor: "td",
        ..rec("note-1", "note", r#"{"t":"new"}"#, Some(1))
    })
    .unwrap();
    d.put_record(&rec("wall-1", "led_wall", r#"{"cols":14}"#, Some(2)))
        .unwrap();
    let r = send_snapshot(&root, &m, &mut d, "snap2");
    assert_eq!(r.fast_forwarded, ["note-1"], "untouched record refreshed");
    assert_eq!(
        r.conflicts.len(),
        1,
        "edited record is flagged, not overwritten"
    );
    assert_eq!(
        d.get_record("wall-1").unwrap().unwrap().payload,
        r#"{"cols":14}"#
    );
    assert_eq!(d.get_record("note-1").unwrap().unwrap().revision, 2);
}

#[test]
fn bad_packages_are_refused_and_change_nothing() {
    let root = tmp();
    let mut m = master(&root);
    let mut d = ProjectStore::create(&root.join("dept")).unwrap();
    send_snapshot(&root, &m, &mut d, "snap");
    // changes from a department the master does not have
    let mut stranger = d
        .export_package("dept-video", PackageKind::Changes, "x")
        .unwrap();
    stranger.dept.id = "dept-ghost".into();
    for it in &mut stranger.items {
        for r in &mut it.revs {
            r.owner_dept = Some("dept-ghost".into());
        }
    }
    assert_eq!(
        err(m.apply_package(&stranger, "abc", "td").unwrap_err()),
        WriteError::UnknownDepartment("dept-ghost".into())
    );
    // a revision not owned by the package's department
    d.put_record(&rec("wall-1", "led_wall", r#"{"cols":14}"#, Some(2)))
        .unwrap();
    let mut pkg = d
        .export_package("dept-video", PackageKind::Changes, "x")
        .unwrap();
    pkg.items[0].revs[0].owner_dept = Some("dept-audio".into());
    assert!(m.apply_package(&pkg, "abc", "td").is_err());
    assert!(m.preview_package(&pkg).is_err());
    // archived department cannot receive new records, and nothing is half applied
    let mut pkg = d
        .export_package("dept-video", PackageKind::Changes, "x")
        .unwrap();
    let mut extra = pkg.items[0].clone();
    extra.id = "new-1".into();
    extra.base = None;
    extra.revs[0].revision = 1;
    extra.revs.truncate(1);
    pkg.items.push(extra);
    let rev = m.get_department("dept-video").unwrap().unwrap().revision;
    m.set_department_archived("dept-video", true, rev, "td", "")
        .unwrap();
    let before = m.get_record("wall-1").unwrap().unwrap().revision;
    assert_eq!(
        err(m.apply_package(&pkg, "abc", "td").unwrap_err()),
        WriteError::DepartmentArchived("dept-video".into())
    );
    assert_eq!(
        m.get_record("wall-1").unwrap().unwrap().revision,
        before,
        "all or nothing"
    );
    assert!(m.get_record("new-1").unwrap().is_none());
    assert!(m.sync_log().unwrap().is_empty());
}

#[test]
fn package_files_are_verified_and_never_overwritten() {
    let root = tmp();
    let m = master(&root);
    let pkg = m
        .export_package("dept-video", PackageKind::Snapshot, "td")
        .unwrap();
    let file = root.join("p.stagebay-dept");
    write_package_file(&file, &pkg).unwrap();
    assert!(write_package_file(&file, &pkg).is_err(), "no overwrite");
    // flip a payload byte inside the stored body: rebuild the zip with the
    // original manifest but a changed body
    let mut z = zip::ZipArchive::new(std::fs::File::open(&file).unwrap()).unwrap();
    let mut body = String::new();
    std::io::Read::read_to_string(&mut z.by_name("package.json").unwrap(), &mut body).unwrap();
    let mut manifest = String::new();
    std::io::Read::read_to_string(&mut z.by_name("manifest.txt").unwrap(), &mut manifest).unwrap();
    let bad = root.join("bad.stagebay-dept");
    let mut w = zip::ZipWriter::new(std::fs::File::create(&bad).unwrap());
    let o = zip::write::SimpleFileOptions::default();
    w.start_file("package.json", o).unwrap();
    std::io::Write::write_all(&mut w, body.replace("cols", "colz").as_bytes()).unwrap();
    w.start_file("manifest.txt", o).unwrap();
    std::io::Write::write_all(&mut w, manifest.as_bytes()).unwrap();
    w.finish().unwrap();
    assert!(
        read_package_file(&bad).is_err(),
        "changed content is refused"
    );
    assert!(read_package_file(&root.join("missing.stagebay-dept")).is_err());
    std::fs::write(root.join("junk.stagebay-dept"), b"not a zip").unwrap();
    assert!(read_package_file(&root.join("junk.stagebay-dept")).is_err());
}

#[test]
fn database_keeps_the_sync_log_and_conflicts() {
    let root = tmp();
    let mut m = master(&root);
    let mut d = ProjectStore::create(&root.join("dept")).unwrap();
    send_snapshot(&root, &m, &mut d, "snap");
    m.put_record(&SfWrite {
        actor: "td",
        ..rec("wall-1", "led_wall", r#"{"cols":20}"#, Some(2))
    })
    .unwrap();
    d.put_record(&rec("wall-1", "led_wall", r#"{"cols":14}"#, Some(2)))
        .unwrap();
    send_changes(&root, &d, &mut m, "chg");
    drop(m);
    let conn = rusqlite::Connection::open(root.join("master").join("data").join("project.sqlite"))
        .unwrap();
    for sql in [
        "UPDATE sf_sync_log SET actor = 'x'",
        "DELETE FROM sf_sync_log",
        "DELETE FROM sf_conflict",
        "UPDATE sf_conflict SET status = 'bogus'",
        "UPDATE sf_conflict SET theirs = 'not json'",
    ] {
        assert!(conn.execute(sql, []).is_err(), "{sql} must be refused");
    }
}
