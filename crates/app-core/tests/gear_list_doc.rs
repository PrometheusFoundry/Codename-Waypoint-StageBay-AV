//! The gear list document is validated, stored canonically and reloaded with the project.

use cablepath_app_core::ProjectWorkspace;
use cablepath_gearlist::GearList;

#[test]
fn gear_list_round_trips_and_refuses_bad_text() {
    let dir = std::env::temp_dir().join(format!(
        "cpav-gearlist-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("synthetic.cablepath");
    let mut ws = ProjectWorkspace::create(&path).unwrap();
    assert_eq!(ws.state().unwrap().gear_list, None);
    assert!(ws.set_gear_list(Some("not json")).is_err());
    assert!(ws.set_gear_list(Some("{\"cases\":5}")).is_err());
    assert_eq!(ws.state().unwrap().gear_list, None);
    let mut l = GearList::default();
    l.add_case("c1", "Caisse 1", "Rack").unwrap();
    let j = serde_json::to_string(&l).unwrap();
    let st = ws.set_gear_list(Some(&j)).unwrap();
    assert_eq!(st.gear_list.as_deref(), Some(j.as_str()));
    assert_eq!(ws.set_gear_list(None).unwrap().gear_list, None);
    let _ = std::fs::remove_dir_all(dir);
}
