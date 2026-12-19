//! Manual project backups (spec §13): consistent copy, never overwritten,
//! read-only check, damaged and foreign files reported. Synthetic data only.

use cablepath_project_store::*;

fn tmp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-bk-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn project(name: &str) -> (std::path::PathBuf, ProjectStore) {
    let p = tmp(name).join("B.cablepath");
    let mut s = ProjectStore::create(&p).unwrap();
    s.accept_issue("W:C-1", "W", "msg", "Revue", "raison")
        .unwrap();
    (p, s)
}

#[test]
fn a_backup_is_a_consistent_copy_that_opens_as_its_own_project() {
    let (p, s) = project("copy");
    assert!(s.list_backups().unwrap().is_empty());
    let b = s.create_backup("B", "20261213-101500").unwrap();
    assert!(b.ok && b.problem.is_none(), "{b:?}");
    assert_eq!(b.schema_version, Some(LATEST_SCHEMA_VERSION));
    assert_eq!(b.file_name, "B-20261213-101500.cpbak");
    assert!(b.path.starts_with(p.join(BACKUP_DIR)) && b.bytes > 0);
    // Opening the copy as a project (in a scratch folder) shows the data.
    let scratch = tmp("copy-open").join("R.cablepath");
    std::fs::create_dir_all(scratch.join("data")).unwrap();
    std::fs::copy(&b.path, scratch.join("data").join("project.sqlite")).unwrap();
    let r = ProjectStore::open(&scratch).unwrap();
    assert_eq!(r.load_dispositions().unwrap().len(), 1);
    // The live project is unchanged and still writable.
    assert_eq!(s.load_dispositions().unwrap().len(), 1);
}

#[test]
fn backups_never_overwrite_and_list_sorted_by_name() {
    let (_p, s) = project("names");
    let a = s.create_backup("B", "20261213-101500").unwrap();
    let b = s.create_backup("B", "20261213-101500").unwrap();
    let c = s.create_backup("B", "20261213-111500").unwrap();
    assert_ne!(a.path, b.path);
    assert_eq!(b.file_name, "B-20261213-101500-1.cpbak");
    let names: Vec<String> = s
        .list_backups()
        .unwrap()
        .into_iter()
        .map(|i| i.file_name)
        .collect();
    assert_eq!(
        names,
        // Plain byte order: "-1" sorts before ".cpbak".
        vec![b.file_name, a.file_name, c.file_name],
        "sorted by name"
    );
    // Odd labels and stamps cannot escape the folder or break the SQL.
    let odd = s.create_backup("a/../b'c", "x\\y").unwrap();
    assert_eq!(odd.file_name, "a____b_c-x_y.cpbak");
    assert!(
        odd.path
            .starts_with(s.list_backups().unwrap()[0].path.parent().unwrap())
    );
}

#[test]
fn damaged_foreign_and_newer_files_are_reported_not_trusted() {
    let (p, s) = project("bad");
    let good = s.create_backup("B", "1").unwrap();
    let dir = p.join(BACKUP_DIR);
    std::fs::write(dir.join("text.cpbak"), b"not a database at all").unwrap();
    // A valid SQLite file that is not a CablePath project.
    {
        let c = rusqlite::Connection::open(dir.join("foreign.cpbak")).unwrap();
        c.execute_batch("CREATE TABLE t(x);").unwrap();
    }
    // A truncated copy of a real backup.
    let bytes = std::fs::read(&good.path).unwrap();
    std::fs::write(dir.join("cut.cpbak"), &bytes[..bytes.len() / 2]).unwrap();
    // Other files in the folder are ignored.
    std::fs::write(dir.join("readme.txt"), b"x").unwrap();
    let list = s.list_backups().unwrap();
    assert_eq!(list.len(), 4);
    let by = |n: &str| list.iter().find(|i| i.file_name == n).unwrap();
    assert!(by(&good.file_name).ok);
    assert!(!by("text.cpbak").ok && by("text.cpbak").problem.is_some());
    assert!(!by("foreign.cpbak").ok);
    assert_eq!(
        by("foreign.cpbak").problem.as_deref(),
        Some("ce n'est pas un projet CablePath")
    );
    assert!(!by("cut.cpbak").ok, "{:?}", by("cut.cpbak"));
    // Listing a project folder without backups, or a missing one, is empty.
    assert!(list_backups_in(&tmp("none")).unwrap().is_empty());
}
