//! The equipment document is validated, stored canonically and reloaded.

use cablepath_app_core::ProjectWorkspace;

fn project_path() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-gear-{}-{}",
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
fn gear_is_validated_stored_and_reloaded() {
    let path = project_path();
    let mut ws = ProjectWorkspace::create(&path).unwrap();
    assert_eq!(ws.state().unwrap().gear, None);
    assert!(ws.set_gear(Some("not json")).is_err());
    assert!(ws.set_gear(Some("{\"items\":5}")).is_err());
    assert_eq!(ws.state().unwrap().gear, None);

    let mut g = cablepath_gear::Gear::default();
    g.add_item("CONSOLE", "Console").unwrap();
    let json = serde_json::to_string(&g).unwrap();
    assert_eq!(
        ws.set_gear(Some(&json)).unwrap().gear.as_deref(),
        Some(json.as_str())
    );
    drop(ws);
    let ws = ProjectWorkspace::open(&path).unwrap();
    assert_eq!(ws.state().unwrap().gear.as_deref(), Some(json.as_str()));
    let mut ws = ws;
    assert_eq!(ws.set_gear(None).unwrap().gear, None);
}
