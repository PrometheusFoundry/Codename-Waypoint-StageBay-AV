//! Racks and IP plan documents are validated, stored canonically, reloaded, and refer to
//! the equipment document without copying it.

use cablepath_app_core::ProjectWorkspace;
use cablepath_gear::Gear;
use cablepath_ipplan::IpPlan;
use cablepath_rack::{Content, Face, Placement, Racks};

fn project_path() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-rackip-{}-{}",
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
fn racks_and_ip_plan_round_trip_and_refuse_bad_text() {
    let path = project_path();
    let mut ws = ProjectWorkspace::create(&path).unwrap();
    let st = ws.state().unwrap();
    assert_eq!((st.racks, st.ip_plan), (None, None));
    assert!(ws.set_racks(Some("not json")).is_err());
    assert!(ws.set_racks(Some("{\"racks\":5}")).is_err());
    assert!(ws.set_ip_plan(Some("[1]")).is_err());
    assert_eq!(ws.state().unwrap().racks, None);

    let mut gear = Gear::default();
    gear.add_item("MIX", "Console").unwrap();
    gear.items[0].ip = "10.0.1.5".into();
    ws.set_gear(Some(&serde_json::to_string(&gear).unwrap()))
        .unwrap();

    let mut racks = Racks::default();
    racks.add_rack("r1", "Baie 1", 12).unwrap();
    racks
        .place(
            "r1",
            Placement {
                id: "p1".into(),
                content: Content::Device("MIX".into()),
                face: Face::Front,
                ru: 1,
                height: 2,
                parts: 1,
                slot: 0,
            },
            &gear,
        )
        .unwrap();
    let rj = serde_json::to_string(&racks).unwrap();
    let mut plan = IpPlan::default();
    plan.add_network("ctl", "Contr\u{f4}le", "10.0.1.0/24", None)
        .unwrap();
    let pj = serde_json::to_string(&plan).unwrap();
    ws.set_racks(Some(&rj)).unwrap();
    ws.set_ip_plan(Some(&pj)).unwrap();
    drop(ws);

    let mut ws = ProjectWorkspace::open(&path).unwrap();
    let st = ws.state().unwrap();
    assert_eq!(st.racks.as_deref(), Some(rj.as_str()));
    assert_eq!(st.ip_plan.as_deref(), Some(pj.as_str()));
    // The IP stays in the equipment document, not in the plan.
    assert!(st.gear.unwrap().contains("10.0.1.5"));
    assert!(!st.ip_plan.unwrap().contains("10.0.1.5"));
    assert_eq!(ws.set_racks(None).unwrap().racks, None);
    assert_eq!(ws.set_ip_plan(None).unwrap().ip_plan, None);
}
