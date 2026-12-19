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
