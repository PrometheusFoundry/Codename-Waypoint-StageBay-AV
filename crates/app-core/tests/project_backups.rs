//! Project backups through the workspace (spec §13), SYNTHETIC data only.

use cablepath_app_core::ProjectWorkspace;
use std::path::PathBuf;

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-bkws-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_backup_is_stamped_listed_checked_and_never_replaced() {
    let p = tmp("flow").join("Salle 710.cablepath");
    let ws = ProjectWorkspace::create(&p).unwrap();
    assert!(ws.list_backups().unwrap().is_empty());
    let a = ws.create_backup("2026-12-13T15:04:05Z").unwrap();
    assert!(a.ok && a.problem.is_none(), "{a:?}");
    assert_eq!(a.file_name, "Salle_710-20261213-150405.cpbak");
    assert!(a.path.ends_with(&a.file_name) && a.bytes > 0);
    // The same second again: a new file, the first untouched.
    let b = ws.create_backup("2026-12-13T15:04:05Z").unwrap();
    assert_eq!(b.file_name, "Salle_710-20261213-150405-1.cpbak");
    let list = ws.list_backups().unwrap();
    assert_eq!(list.len(), 2);
    assert!(list.iter().all(|i| i.ok));
    assert!(ws.state().is_ok());
    // A file damaged afterwards is reported, not trusted.
    std::fs::write(&a.path, b"damaged").unwrap();
    let list = ws.list_backups().unwrap();
    let hit = list.iter().find(|i| i.file_name == a.file_name).unwrap();
    assert!(!hit.ok && hit.problem.is_some());
    assert!(list.iter().find(|i| i.file_name == b.file_name).unwrap().ok);
}

#[test]
fn restore_goes_to_a_new_project_and_refuses_unsafe_requests() {
    let root = tmp("restore");
    let p = root.join("Salle.cablepath");
    let ws = ProjectWorkspace::create(&p).unwrap();
    let b = ws.create_backup("2026-12-13T15:04:05Z").unwrap();
    let dest = root.join("Salle restauree.cablepath");
    let r = ws.restore_backup(&b.file_name, &dest).unwrap();
    assert_eq!((r.copied_files, r.bad_copies), (0, 0));
    assert!(r.path.ends_with("Salle restauree.cablepath"));
    // The restored folder opens as its own project.
    let reopened = ProjectWorkspace::open(&dest).unwrap();
    assert_eq!(reopened.name(), "Salle restauree");
    // Never over the open project or an existing folder.
    assert!(ws.restore_backup(&b.file_name, &p).is_err());
    assert!(ws.restore_backup(&b.file_name, &dest).is_err());
    // File names are plain names of this project's backups only.
    for bad in [
        "",
        ".",
        "..",
        "../x.cpbak",
        "a/b.cpbak",
        "a\\b.cpbak",
        "inconnu.cpbak",
    ] {
        assert!(
            ws.restore_backup(bad, &root.join("X.cablepath")).is_err(),
            "{bad}"
        );
    }
    assert!(!root.join("X.cablepath").exists());
    // The destination must be a local absolute `.cablepath` path.
    assert!(
        ws.restore_backup(&b.file_name, &root.join("plain"))
            .is_err()
    );
    assert!(
        ws.restore_backup(&b.file_name, std::path::Path::new("rel.cablepath"))
            .is_err()
    );
}

#[test]
fn an_archive_is_stamped_verified_and_never_replaced() {
    let root = tmp("archive");
    let p = root.join("Salle 710.cablepath");
    let ws = ProjectWorkspace::create(&p).unwrap();
    let a = ws.create_archive(None, "2026-12-19T12:00:00Z").unwrap();
    assert!(
        a.path.ends_with("Salle_710-20261219-120000.zip"),
        "{}",
        a.path
    );
    assert!(a.files >= 2 && a.bytes > 0);
    let out = root.join("Livraison.zip");
    let b = ws
        .create_archive(Some(&out), "2026-12-19T12:00:00Z")
        .unwrap();
    assert_eq!(b.path, out.to_string_lossy());
    assert!(
        ws.create_archive(Some(&out), "2026-12-19T12:00:00Z")
            .is_err()
    );
    assert!(
        ws.create_archive(Some(&root.join("x.txt")), "2026-12-19T12:00:00Z")
            .is_err()
    );
}
