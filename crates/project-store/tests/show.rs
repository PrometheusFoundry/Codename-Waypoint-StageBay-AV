//! Migration 15: the run of show saves and loads as one unit. Synthetic data only.

use cablepath_project_store::*;

fn tmp() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-show-{}-{}",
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
fn run_of_show_round_trips_keeps_order_and_rolls_back_a_bad_save() {
    let root = tmp();
    let dir = root.join("p");
    let mut store = ProjectStore::create(&dir).unwrap();
    assert_eq!(store.load_show().unwrap(), ShowRecord::default());
    let r = ShowRecord {
        cues: vec![
            ("Message start".into(), 1_800_000),
            ("Marker".into(), 0),
            ("End".into(), 60_000),
        ],
    };
    store.save_show(&r).unwrap();
    drop(store);
    let mut store = ProjectStore::open(&dir).unwrap();
    assert_eq!(store.load_show().unwrap(), r, "order kept");
    let bad = ShowRecord {
        cues: vec![("ok".into(), 1), ("  ".into(), 5)],
    };
    assert!(store.save_show(&bad).is_err(), "blank name refused");
    let neg = ShowRecord {
        cues: vec![("x".into(), -1)],
    };
    assert!(store.save_show(&neg).is_err(), "negative length refused");
    assert_eq!(
        store.load_show().unwrap(),
        r,
        "failed saves leave the old list"
    );
    let _ = std::fs::remove_dir_all(root);
}
