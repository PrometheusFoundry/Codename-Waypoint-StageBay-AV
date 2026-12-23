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
    let ctl = ProjectCtl::inert(true, true);
    ctl.gear.set(Some(gear_json));
    ctl.racks.set(Some(racks_doc(&g)));
    let html = view! { <RacksSection ctl=Some(ctl) /> }.to_html();
    assert!(html.contains("data-testid=\"rack-elevation\""), "{html}");
    assert!(html.contains("Switch cœur"), "{html}");
    assert!(html.contains("U12") && html.contains("U1<"), "{html}");
    // The other device is not placed yet.
    assert!(html.contains("1 appareils non placés"), "{html}");
}

#[test]
fn ip_page_lists_addresses_and_reports_a_duplicate() {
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
        html.contains("10.0.1.9") && html.contains("VLAN 20"),
        "{html}"
    );
    // SW and SRV share 10.0.1.5: an open finding with an Accept button.
    assert!(html.contains("data-testid=\"ip-accept\""), "{html}");
}
