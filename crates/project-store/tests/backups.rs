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

#[test]
fn restore_makes_a_new_project_with_its_data_and_stored_originals() {
    let (p, mut s) = project("restore");
    let root = p.parent().unwrap().to_path_buf();
    let original = root.join("venue.dxf");
    std::fs::write(&original, b"0\nSECTION\n").unwrap();
    s.register_source(&original, SourcePolicy::Copy).unwrap();
    let b = s.create_backup("B", "20261213-101500").unwrap();
    // Later work in the live project is not in the backup.
    s.accept_issue("W:C-2", "W", "m", "Revue", "r").unwrap();
    drop(s);

    let dest = root.join("Restaure.cablepath");
    let rep = restore_backup(&b.path, &dest).unwrap();
    assert_eq!((rep.copied_files, rep.bad_copies), (1, 0), "{rep:?}");
    let r = ProjectStore::open(&dest).unwrap();
    assert_eq!(
        r.load_dispositions().unwrap().len(),
        1,
        "state at backup time"
    );
    let src = r.sources().unwrap();
    assert_eq!(src.len(), 1);
    assert_eq!(r.verify_source(&src[0].id).unwrap(), SourceCheck::Matches);
    let stored = dest.join(src[0].stored_path.as_ref().unwrap());
    assert!(
        std::fs::metadata(&stored).unwrap().permissions().readonly(),
        "restored original stays read-only"
    );
    // The live project is untouched (2 acceptances).
    let live = ProjectStore::open(&p).unwrap();
    assert_eq!(live.load_dispositions().unwrap().len(), 2);
    assert_eq!(live.list_backups().unwrap().len(), 1);
}

#[test]
fn restore_never_overwrites_and_leaves_nothing_behind_on_failure() {
    let (p, s) = project("restore-refuse");
    let b = s.create_backup("B", "1").unwrap();
    let root = p.parent().unwrap().to_path_buf();
    // Existing folder: refused, untouched.
    let taken = root.join("Taken.cablepath");
    std::fs::create_dir_all(&taken).unwrap();
    std::fs::write(taken.join("keep.txt"), b"x").unwrap();
    assert!(matches!(
        restore_backup(&b.path, &taken),
        Err(StoreError::AlreadyExists(_))
    ));
    assert!(taken.join("keep.txt").is_file());
    // Missing parent.
    assert!(matches!(
        restore_backup(&b.path, &root.join("nope").join("X.cablepath")),
        Err(StoreError::ParentMissing(_))
    ));
    // A damaged backup: refused before any folder is created.
    let bad = p.join(BACKUP_DIR).join("bad.cpbak");
    std::fs::write(&bad, b"not a database").unwrap();
    let dest = root.join("FromBad.cablepath");
    assert!(matches!(
        restore_backup(&bad, &dest),
        Err(StoreError::Corrupt(_))
    ));
    assert!(!dest.exists());
}

#[test]
fn a_backup_moved_away_restores_with_its_missing_copies_reported() {
    let (p, mut s) = project("restore-moved");
    let root = p.parent().unwrap().to_path_buf();
    let original = root.join("pull.csv");
    std::fs::write(&original, b"a,b\n1,2\n").unwrap();
    s.register_source(&original, SourcePolicy::Copy).unwrap();
    let b = s.create_backup("B", "1").unwrap();
    // The operator keeps only the .cpbak file elsewhere.
    let away = root.join("elsewhere");
    std::fs::create_dir_all(&away).unwrap();
    let moved = away.join("kept.cpbak");
    std::fs::copy(&b.path, &moved).unwrap();
    let dest = root.join("Moved.cablepath");
    let rep = restore_backup(&moved, &dest).unwrap();
    assert_eq!((rep.copied_files, rep.bad_copies), (0, 1), "{rep:?}");
    assert!(ProjectStore::open(&dest).is_ok());
}

#[test]
fn only_a_backup_in_a_backups_folder_brings_stored_originals() {
    let (p, mut s) = project("restore-strict");
    let root = p.parent().unwrap().to_path_buf();
    let original = root.join("a.dxf");
    std::fs::write(&original, b"0\nEOF\n").unwrap();
    s.register_source(&original, SourcePolicy::Copy).unwrap();
    let b = s.create_backup("B", "1").unwrap();
    // A copy of the backup kept in a sibling folder of the project's own
    // `sources/` parent must not pull files from an unrelated tree.
    let stray = p.join("misc");
    std::fs::create_dir_all(&stray).unwrap();
    let kept = stray.join("kept.cpbak");
    std::fs::copy(&b.path, &kept).unwrap();
    let rep = restore_backup(&kept, &root.join("Stray.cablepath")).unwrap();
    assert_eq!(rep.copied_files, 0, "{rep:?}");
}
