//! Gear page (SSR): no project, an empty project, saved equipment with a patch list.
use cablepath_desktop_ui::gear_ui::GearSection;
use cablepath_desktop_ui::project_ui::ProjectCtl;
use cablepath_gear::{Dir, End, Gear, numbered_ports};
use leptos::prelude::*;

fn rig() -> String {
    let mut g = Gear::default();
    g.add_item("SB", "Stage box").unwrap();
    g.add_item("CON", "Console").unwrap();
    let o = numbered_ports("OUT", 2, "XLR analog", Dir::Out, "XLR").unwrap();
    g.add_module("SB", "Output card", o).unwrap();
    let i = numbered_ports("IN", 2, "XLR analog", Dir::In, "XLR").unwrap();
    g.add_module("CON", "Input card", i).unwrap();
    g.add_patch(
        End {
            item: "SB".into(),
            port: "OUT1".into(),
        },
        End {
            item: "CON".into(),
            port: "IN2".into(),
        },
        "C-007",
    )
    .unwrap();
    serde_json::to_string(&g).unwrap()
}

fn render(open: bool, doc: Option<String>) -> String {
    let ctl = ProjectCtl::inert(open, true);
    ctl.gear.set(doc);
    view! { <GearSection ctl=Some(ctl).filter(|c| c.open.get_untracked()) /> }.to_html()
}

#[test]
fn without_a_project_it_asks_to_open_one() {
    let html = render(false, None);
    assert!(html.contains("gear-no-project"), "{html}");
}

#[test]
fn an_empty_project_invites_the_first_device() {
    let html = render(true, None);
    assert!(html.contains("gear-empty"), "{html}");
    assert!(html.contains("gear-add-item"), "{html}");
}

#[test]
fn saved_equipment_shows_modules_ports_and_the_patch_list() {
    let html = render(true, Some(rig()));
    assert!(
        html.contains("gear-item-SB") && html.contains("gear-item-CON"),
        "{html}"
    );
    assert!(html.contains("gear-module-M1"), "{html}");
    assert!(html.contains("C-007"), "{html}");
    // 4 ports, 2 used: 2 left.
    assert!(html.contains("2 ports non patch"), "{html}");
    // The patch list can be exported.
    let at = html.find("data-testid=\"gear-export\"").unwrap();
    let tag = &html[at..at + html[at..].find('>').unwrap()];
    assert!(!tag.contains("disabled"), "{tag}");
}

#[test]
fn unreadable_saved_text_is_treated_as_empty_not_a_crash() {
    let html = render(true, Some("garbage".into()));
    assert!(html.contains("gear-empty"), "{html}");
}

#[test]
fn library_block_adapters_and_sub_diagrams_render() {
    use cablepath_library::gear_link::{patch, place_device};
    let mut g = Gear::default();
    place_device(
        &mut g,
        "CAM1",
        "Cam 1",
        "gen-sdi-camera",
        Default::default(),
        None,
    )
    .unwrap();
    let cards = [("A".to_string(), "sdi-in4".to_string())].into();
    place_device(&mut g, "SW", "Mixeur", "gen-switcher-2slot", cards, None).unwrap();
    patch(
        &mut g,
        End {
            item: "CAM1".into(),
            port: "SDI-OUT".into(),
        },
        End {
            item: "SW".into(),
            port: "A/IN1".into(),
        },
        "C1",
    )
    .unwrap();
    let html = render(true, Some(serde_json::to_string(&g).unwrap()));
    assert!(
        html.contains("gear-lib-model") && html.contains("gear-add-item"),
        "{html}"
    );
    assert!(
        html.contains("gear-subdiagrams") && html.contains("VIDEO"),
        "{html}"
    );
    assert!(html.contains("gear-adapters"));
}
