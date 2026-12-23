//! Gear list page (SSR): no project, saved cases and bundles with the merged list and findings,
//! and reachable from the Documentation workspace.
use cablepath_desktop_ui::gearlist_ui::GearListSection;
use cablepath_desktop_ui::project_ui::ProjectCtl;
use cablepath_desktop_ui::workspace_state::{Section, Space};
use cablepath_gear::Gear;
use cablepath_gearlist::{Content, GearList};
use leptos::prelude::*;

#[test]
fn the_page_is_in_the_documentation_workspace() {
    assert!(Space::Documentation.sections().contains(&Section::GearList));
    assert_eq!(Space::of(Section::GearList), Some(Space::Documentation));
}

#[test]
fn without_a_project_it_asks_to_open_one() {
    let html = view! { <GearListSection ctl=None /> }.to_html();
    assert!(html.contains("gearlist-no-project"), "{html}");
}

#[test]
fn it_shows_cases_the_merged_list_spares_and_findings() {
    let mut g = Gear::default();
    g.add_item("M1", "Moniteur").unwrap();
    g.add_item("SW", "Switch").unwrap();
    let mut l = GearList::default();
    l.add_case("c1", "Caisse vidéo", "Rack").unwrap();
    l.add_line("c1", Content::Device("M1".into()), 1, &g)
        .unwrap();
    l.add_line("c1", Content::Free("Rallonge 10 m".into()), 3, &g)
        .unwrap();
    l.add_bundle("b1", "XLR", "rouge", Some(10_000), 12)
        .unwrap();
    l.set_spare_percent(10).unwrap();
    let ctl = ProjectCtl::inert(true, true);
    ctl.gear.set(Some(serde_json::to_string(&g).unwrap()));
    ctl.gear_list.set(Some(serde_json::to_string(&l).unwrap()));
    let html = view! { <GearListSection ctl=Some(ctl) /> }.to_html();
    assert!(html.contains("Caisse vidéo"), "{html}");
    assert!(html.contains("data-testid=\"gearlist-merged\""), "{html}");
    assert!(html.contains("Rallonge 10 m"), "{html}");
    assert!(html.contains("Rechange"), "{html}");
    // SW is in no case, and the case has no stated weight.
    assert!(html.contains("aucune caisse"), "{html}");
    assert!(html.contains("1 caisse sans poids"), "{html}");
    // No stated weight at all: no total, and never "0 kg".
    assert!(!html.contains("gearlist-weight"), "{html}");
    // The list names the case, and gives lengths in metres.
    assert!(html.contains("<td>Caisse vidéo</td>"), "{html}");
    assert!(html.contains("rouge \u{b7} 10 m"), "{html}");
}

#[test]
fn it_offers_case_ranges_rack_cases_and_led_cases() {
    let mut g = Gear::default();
    g.add_item("SW", "Switch").unwrap();
    let mut racks = cablepath_rack::Racks::default();
    racks.add_rack("r1", "Baie régie", 12).unwrap();
    let ctl = ProjectCtl::inert(true, true);
    ctl.gear.set(Some(serde_json::to_string(&g).unwrap()));
    ctl.racks.set(Some(serde_json::to_string(&racks).unwrap()));
    let html = view! { <GearListSection ctl=Some(ctl) /> }.to_html();
    for id in [
        "case-range",
        "case-rack-add",
        "case-led-add",
        "case-led-wall",
    ] {
        assert!(
            html.contains(&format!("data-testid=\"{id}\"")),
            "{id}: {html}"
        );
    }
    assert!(html.contains("Baie régie"), "{html}");
}
