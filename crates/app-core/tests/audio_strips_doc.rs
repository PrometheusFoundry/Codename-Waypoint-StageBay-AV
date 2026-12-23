//! The audio strips are validated, stored, reloaded and cleared with the project. Synthetic data only.

use cablepath_app_core::ProjectWorkspace;
use cablepath_audio::{Bank, Kind};
use std::path::PathBuf;

fn project_path(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-aud-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("synthetic.cablepath")
}

fn edited_doc() -> String {
    let mut bank = Bank::x32();
    let s = bank.find_mut(Kind::Ch, 3).unwrap();
    s.name = "Kick".into();
    s.fader = 0.5;
    bank.set_param(Kind::Ch, 3, "hpf_on", 1.0).unwrap();
    bank.set_param(Kind::Ch, 3, "eq.2.g", 4.5).unwrap();
    bank.scene().to_json()
}

#[test]
fn strips_are_stored_reloaded_and_cleared() {
    let path = project_path("roundtrip");
    let mut ws = ProjectWorkspace::create(&path).unwrap();
    assert_eq!(ws.state().unwrap().audio_strips, None);

    let doc = edited_doc();
    let st = ws.set_audio_strips(Some(&doc)).unwrap();
    assert_eq!(st.audio_strips.as_deref(), Some(doc.as_str()));
    drop(ws);

    let mut ws = ProjectWorkspace::open(&path).unwrap();
    let stored = ws.state().unwrap().audio_strips.expect("stored");
    let scene = cablepath_audio::scene::Scene::parse(&stored).unwrap();
    let bank = Bank::from_scene(&scene);
    let s = bank
        .strips
        .iter()
        .find(|s| s.kind == Kind::Ch && s.n == 3)
        .unwrap();
    assert_eq!(s.name, "Kick");
    assert!((s.fader - 0.5).abs() < 1e-6);
    assert_eq!(s.proc.get("hpf_on"), Some(1.0));
    assert_eq!(s.proc.get("eq.2.g"), Some(4.5));

    let st = ws.set_audio_strips(None).unwrap();
    assert_eq!(st.audio_strips, None);
}

#[test]
fn a_bad_document_is_refused_and_the_old_one_kept() {
    let path = project_path("bad");
    let mut ws = ProjectWorkspace::create(&path).unwrap();
    let doc = edited_doc();
    ws.set_audio_strips(Some(&doc)).unwrap();
    for bad in [
        "not json",
        r#"{"format":99,"strips":[]}"#,
        r#"{"format":1,"strips":[{"kind":"nope","n":1}]}"#,
        r#"{"format":1,"strips":[{"kind":"ch","n":99}]}"#,
    ] {
        assert!(ws.set_audio_strips(Some(bad)).is_err(), "{bad}");
    }
    assert_eq!(
        ws.state().unwrap().audio_strips.as_deref(),
        Some(doc.as_str())
    );
}
