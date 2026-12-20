//! The LED wall project is stored in the project folder and survives a reopen.

use cablepath_app_core::ProjectWorkspace;
use std::path::PathBuf;

fn project_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-led-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("synthetic.cablepath")
}

#[test]
fn led_project_is_validated_stored_and_reloaded() {
    let path = project_dir("roundtrip");
    let mut ws = ProjectWorkspace::create(&path).unwrap();
    assert_eq!(ws.state().unwrap().led_project, None);

    // Not a planner project: refused, nothing stored.
    assert!(ws.set_led_project(Some("{\"nope\":1}")).is_err());
    assert!(ws.set_led_project(Some("not json")).is_err());
    assert_eq!(ws.state().unwrap().led_project, None);

    let json = serde_json::to_string(&cablepath_ledwall::LedProject {
        name: "synthetic".into(),
        ..Default::default()
    })
    .unwrap();
    let st = ws.set_led_project(Some(&json)).unwrap();
    assert_eq!(st.led_project.as_deref(), Some(json.as_str()));
    drop(ws);

    let ws = ProjectWorkspace::open(&path).unwrap();
    assert_eq!(
        ws.state().unwrap().led_project.as_deref(),
        Some(json.as_str())
    );
}
