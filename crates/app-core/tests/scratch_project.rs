//! Work without a named project, SYNTHETIC data only.

use cablepath_app_core::scratch::{SCRATCH_NAME, open_scratch, retire_scratch, save_scratch_as};
use std::path::PathBuf;

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-scratch-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn led() -> String {
    serde_json::to_string(&cablepath_ledwall::LedProject {
        name: "synthetic".into(),
        ..Default::default()
    })
    .unwrap()
}

#[test]
fn work_without_a_project_is_kept_until_the_next_start() {
    let root = tmp("keep").join("not made yet");
    let mut ws = open_scratch(&root).unwrap();
    let st = ws.set_led_project(Some(&led()));
    let saved = match st {
        Ok(st) => {
            assert!(st.scratch);
            st.led_project
        }
        Err(e) => panic!("{e}"),
    };
    drop(ws);
    let again = open_scratch(&root).unwrap().state().unwrap();
    assert!(again.scratch);
    assert_eq!(again.led_project, saved);
}

#[test]
fn saving_as_a_project_copies_the_work_and_starts_fresh() {
    let base = tmp("saveas");
    let root = base.join("scratch");
    let dest = base.join("Salle 710.cablepath");
    let mut ws = open_scratch(&root).unwrap();
    let led = ws.set_led_project(Some(&led())).unwrap().led_project;
    let mut named = save_scratch_as(&mut ws, &dest, "2026-12-22T15:04:05Z").unwrap();
    let st = named.state().unwrap();
    assert!(!st.scratch);
    assert_eq!(st.project_name, "Salle 710");
    assert_eq!(st.led_project, led);
    // An existing folder is refused, and a named project is not a scratch.
    assert!(save_scratch_as(&mut ws, &dest, "2026-12-22T15:04:06Z").is_err());
    let other = base.join("Autre.cablepath");
    assert!(save_scratch_as(&mut named, &other, "2026-12-22T15:04:07Z").is_err());
    assert!(!other.exists());
    drop(ws);
    retire_scratch(&root).unwrap();
    assert!(root.join("Sans projet (ancien 1).cablepath").is_dir());
    assert_eq!(
        open_scratch(&root).unwrap().state().unwrap().led_project,
        None
    );
}

#[test]
fn a_scratch_that_no_longer_opens_is_kept_aside_and_named() {
    let root = tmp("bad");
    std::fs::create_dir_all(root.join(SCRATCH_NAME)).unwrap();
    std::fs::write(root.join(SCRATCH_NAME).join("note.txt"), "x").unwrap();
    let st = open_scratch(&root).unwrap().state().unwrap();
    assert!(st.scratch);
    assert!(
        st.notices.iter().any(|n| n.contains("ancien 1")),
        "{:?}",
        st.notices
    );
    assert!(
        root.join("Sans projet (ancien 1).cablepath/note.txt")
            .is_file()
    );
}

#[test]
fn saving_as_a_name_without_the_extension_completes_it() {
    let base = tmp("saveas-noext");
    let mut ws = open_scratch(&base.join("scratch")).unwrap();
    let named = save_scratch_as(&mut ws, &base.join("Salle 711"), "2026-12-22T15:04:05Z").unwrap();
    assert_eq!(
        PathBuf::from(named.state().unwrap().project_path),
        base.join("Salle 711.cablepath")
    );
    assert!(!base.join("Salle 711").exists());
}
