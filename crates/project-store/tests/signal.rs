//! Migration 14: signal flow saves and loads as one unit. Synthetic data only.

use cablepath_project_store::*;

fn tmp() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-sig-{}-{}",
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
fn signal_flow_round_trips_and_is_replaced_whole() {
    let root = tmp();
    let dir = root.join("p");
    let mut store = ProjectStore::create(&dir).unwrap();
    assert_eq!(
        store.load_signal_flow().unwrap(),
        SignalFlowRecord::default()
    );
    let r = SignalFlowRecord {
        devices: vec![
            ("cam".into(), "Caméra 1".into()),
            ("sw".into(), "Mélangeur".into()),
        ],
        links: vec![
            ("C2".into(), "cam".into(), "sw".into(), "X".into()),
            ("C1".into(), "sw".into(), "cam".into(), "X".into()),
        ],
        limits_um: vec![("X".into(), 15_000_000)],
    };
    store.save_signal_flow(&r).unwrap();
    drop(store);
    let mut store = ProjectStore::open(&dir).unwrap();
    assert_eq!(store.load_signal_flow().unwrap(), r, "order kept");
    let r2 = SignalFlowRecord {
        devices: vec![("a".into(), "A".into())],
        ..Default::default()
    };
    store.save_signal_flow(&r2).unwrap();
    assert_eq!(store.load_signal_flow().unwrap(), r2);
    // a bad write rolls back whole: duplicate cable id
    let bad = SignalFlowRecord {
        links: vec![
            ("C1".into(), "a".into(), "a".into(), "X".into()),
            ("C1".into(), "a".into(), "a".into(), "X".into()),
        ],
        ..Default::default()
    };
    assert!(store.save_signal_flow(&bad).is_err());
    assert_eq!(
        store.load_signal_flow().unwrap(),
        r2,
        "failed save leaves the old state"
    );
    let _ = std::fs::remove_dir_all(root);
}
