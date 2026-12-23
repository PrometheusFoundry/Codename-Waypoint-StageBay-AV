//! Migration 38: the audio strips document saves, reloads, replaces and clears.
//! Synthetic data only.

use cablepath_project_store::*;

fn tmp() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-audio-{}-{}",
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
fn the_document_survives_closing_and_is_replaced_whole() {
    let root = tmp();
    let dir = root.join("p");
    let mut store = ProjectStore::create(&dir).unwrap();
    assert_eq!(store.load_audio_strips().unwrap(), None);
    store
        .save_audio_strips(Some(r#"{"format":1,"strips":[]}"#))
        .unwrap();
    drop(store);
    let mut store = ProjectStore::open(&dir).unwrap();
    assert_eq!(
        store.load_audio_strips().unwrap().as_deref(),
        Some(r#"{"format":1,"strips":[]}"#)
    );
    store
        .save_audio_strips(Some(r#"{"format":1,"strips":[{"kind":"ch","n":1}]}"#))
        .unwrap();
    assert!(
        store
            .load_audio_strips()
            .unwrap()
            .unwrap()
            .contains("\"ch\"")
    );
    // Not JSON: the table refuses it and the old document stays.
    assert!(store.save_audio_strips(Some("not json")).is_err());
    assert!(
        store
            .load_audio_strips()
            .unwrap()
            .unwrap()
            .contains("\"ch\"")
    );
    store.save_audio_strips(None).unwrap();
    assert_eq!(store.load_audio_strips().unwrap(), None);
    let _ = std::fs::remove_dir_all(&root);
}
