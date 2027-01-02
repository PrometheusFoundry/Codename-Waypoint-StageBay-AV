//! Racks and IP list pages (SSR): no project, saved documents shown, findings shown, and
//! both pages reachable from the workspace page strips.
use cablepath_desktop_ui::ip_ui::IpSection;
use cablepath_desktop_ui::project_ui::ProjectCtl;
use cablepath_desktop_ui::rack_ui::RacksSection;
use cablepath_desktop_ui::workspace_state::{Section, Space};
use cablepath_gear::Gear;
use cablepath_ipplan::{Entry, IpPlan};
use cablepath_rack::{Content, Face, Placement, Racks};
use leptos::prelude::*;

/// Keyed lists need an owner and something to run tasks on, which the app has and a test has not.
fn executor() -> Owner {
    let _ = any_spawner::Executor::init_futures_executor();
    let owner = Owner::new();
    owner.set();
    owner
}

fn gear_doc() -> String {
    let mut g = Gear::default();
    g.add_item("SW", "Switch cœur").unwrap();
    g.add_item("SRV", "Serveur média").unwrap();
    g.items[0].ip = "10.0.1.5".into();
    g.items[1].ip = "10.0.1.5".into();
    serde_json::to_string(&g).unwrap()
}

fn racks_doc(g: &Gear) -> String {
    let mut r = Racks::default();
    r.add_rack("r1", "Baie régie", 12).unwrap();
    r.place(
        "r1",
        Placement {
            id: "p1".into(),
            content: Content::Device("SW".into()),
            face: Face::Front,
            ru: 3,
            height: 2,
            parts: 1,
            slot: 0,
        },
        g,
    )
    .unwrap();
    serde_json::to_string(&r).unwrap()
}

#[test]
fn both_pages_are_reachable_from_their_workspaces() {
    assert!(Space::Documentation.sections().contains(&Section::Racks));
    assert!(Space::Network.sections().contains(&Section::IpList));
    assert_eq!(Space::of(Section::Racks), Some(Space::Documentation));
    assert_eq!(Space::of(Section::IpList), Some(Space::Network));
}

#[test]
fn without_a_project_both_pages_ask_to_open_one() {
    let r = view! { <RacksSection ctl=None /> }.to_html();
    assert!(r.contains("racks-no-project"), "{r}");
    let i = view! { <IpSection ctl=None /> }.to_html();
    assert!(i.contains("ip-no-project"), "{i}");
}

#[test]
fn racks_page_shows_the_elevation_and_the_device_name() {
    let gear_json = gear_doc();
    let g: Gear = serde_json::from_str(&gear_json).unwrap();
    let _owner = executor();
    let ctl = ProjectCtl::inert(true, true);
    ctl.gear.set(Some(gear_json));
    ctl.racks.set(Some(racks_doc(&g)));
    let html = view! { <RacksSection ctl=Some(ctl) /> }.to_html();
    assert!(html.contains("data-testid=\"rack-elevation\""), "{html}");
    assert!(html.contains("Switch cœur"), "{html}");
    assert!(html.contains("U12") && html.contains("U1<"), "{html}");
    // The other device is not placed yet.
    assert!(html.contains("1 appareil non placé"), "{html}");
}

#[test]
fn ip_page_lists_addresses_and_reports_a_duplicate() {
    let _owner = executor();
    let ctl = ProjectCtl::inert(true, true);
    ctl.gear.set(Some(gear_doc()));
    let mut p = IpPlan::default();
    p.add_network("ctl", "Contrôle", "10.0.1.0/24", Some(20))
        .unwrap();
    p.add_entry(Entry {
        id: "a1".into(),
        device: String::new(),
        label: "Caméra".into(),
        ip: "10.0.1.9".into(),
        network: String::new(),
        note: String::new(),
    })
    .unwrap();
    ctl.ip_plan.set(Some(serde_json::to_string(&p).unwrap()));
    let html = view! { <IpSection ctl=Some(ctl) /> }.to_html();
    assert!(html.contains("data-testid=\"ip-list\""), "{html}");
    assert!(
        html.contains("ip-row-e-a1") && html.contains("VLAN 20"),
        "{html}"
    );
    // SW and SRV share 10.0.1.5: an open finding with an Accept button.
    assert!(html.contains("data-testid=\"ip-accept\""), "{html}");
    // Both rows of the clash carry its colour.
    assert_eq!(html.matches("<tr class=\"bad\"").count(), 2, "{html}");
}

#[test]
fn the_elevation_has_draggable_placements_and_drop_rows() {
    let gear_json = gear_doc();
    let g: Gear = serde_json::from_str(&gear_json).unwrap();
    let _owner = executor();
    let ctl = ProjectCtl::inert(true, true);
    ctl.gear.set(Some(gear_json));
    ctl.racks.set(Some(racks_doc(&g)));
    let html = view! { <RacksSection ctl=Some(ctl) /> }.to_html();
    assert!(html.contains("data-testid=\"rack-drag-p1\""), "{html}");
    assert!(html.contains("draggable=\"true\""), "{html}");
    assert!(
        html.contains("data-testid=\"rack-drop-12-front\""),
        "{html}"
    );
    assert!(html.contains("data-testid=\"rack-drop-1-rear\""), "{html}");
}

#[test]
fn dropping_moves_the_placement_and_refuses_an_overlap_or_out_of_range() {
    use cablepath_desktop_ui::rack_ui::drop_move;
    let g: Gear = serde_json::from_str(&gear_doc()).unwrap();
    let mut r: Racks = serde_json::from_str(&racks_doc(&g)).unwrap();
    // p1 is a 2 U device at U3-U4 on the front.
    drop_move(&mut r, "r1", "p1", 8, false).unwrap();
    let p = &r.rack("r1").unwrap().placements[0];
    assert_eq!((p.ru, p.face), (8, Face::Rear));
    // Out of range: U12 for a 2 U device does not fit a 12 U rack; nothing changes.
    assert!(drop_move(&mut r, "r1", "p1", 12, true).is_err());
    assert_eq!(r.rack("r1").unwrap().placements[0].ru, 8);
    // Overlap with another device on the same face is refused.
    r.place(
        "r1",
        Placement {
            id: "p2".into(),
            content: Content::Accessory("Tablette".into()),
            face: Face::Rear,
            ru: 1,
            height: 1,
            parts: 1,
            slot: 0,
        },
        &g,
    )
    .unwrap();
    assert!(drop_move(&mut r, "r1", "p1", 1, false).is_err());
    assert!(drop_move(&mut r, "r1", "zz", 1, false).is_err());
}

#[test]
fn a_full_depth_device_is_drawn_on_both_faces_and_a_half_width_one_takes_half_the_columns() {
    let g: Gear = serde_json::from_str(&gear_doc()).unwrap();
    let mut r: Racks = serde_json::from_str(&racks_doc(&g)).unwrap();
    for (id, face, ru, parts, slot) in [("p2", Face::Both, 6, 1, 0), ("p3", Face::Front, 9, 2, 1)] {
        let content = Content::Accessory(id.into());
        let p = Placement {
            id: id.into(),
            content,
            face,
            ru,
            height: 1,
            parts,
            slot,
        };
        r.place("r1", p, &g).unwrap();
    }
    let _owner = executor();
    let ctl = ProjectCtl::inert(true, true);
    ctl.gear.set(Some(gear_doc()));
    ctl.racks.set(Some(serde_json::to_string(&r).unwrap()));
    let html = view! { <RacksSection ctl=Some(ctl) /> }.to_html();
    assert!(html.contains("data-testid=\"rack-drag-p2\""), "{html}");
    assert!(html.contains("data-testid=\"rack-drag-p2-rear\""), "{html}");
    assert!(html.contains("31 / span 30"), "{html}");
    // 2 U at U3 in a 12 U rack: rows 9 and 10 from the top.
    assert!(html.contains("9 / span 2"), "{html}");
}

#[test]
fn racks_page_shows_which_rack_stands_on_which() {
    let gear_json = gear_doc();
    let g: Gear = serde_json::from_str(&gear_json).unwrap();
    let mut racks: cablepath_rack::Racks = serde_json::from_str(&racks_doc(&g)).unwrap();
    let base = racks.racks[0].id.clone();
    racks.add_rack("case", "Caisse distro", 4).unwrap();
    racks.stack("case", Some(&base)).unwrap();
    let _owner = executor();
    let ctl = ProjectCtl::inert(true, true);
    ctl.gear.set(Some(gear_json));
    ctl.racks.set(Some(serde_json::to_string(&racks).unwrap()));
    let html = view! { <RacksSection ctl=Some(ctl) /> }.to_html();
    assert!(html.contains("data-testid=\"rack-on\""), "{html}");
    assert!(html.contains("data-testid=\"rack-stack\""), "{html}");
    assert!(html.contains("data-testid=\"rack-depth\""), "{html}");
    assert!(html.contains("data-testid=\"rack-load\""), "{html}");
    assert!(html.contains("data-testid=\"rack-power\""), "{html}");
    assert!(html.contains("data-testid=\"rack-front\""), "{html}");
}
