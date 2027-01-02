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

#[test]
fn library_patches_are_drawn_as_a_diagram_with_one_tab_per_sub_diagram() {
    use cablepath_library::gear_link;
    let end = |i: &str, p: &str| End {
        item: i.into(),
        port: p.into(),
    };
    let mut g = Gear::default();
    gear_link::place_device(
        &mut g,
        "CAM",
        "Camera",
        "gen-sdi-camera",
        Default::default(),
        None,
    )
    .unwrap();
    gear_link::place_device(
        &mut g,
        "PRJ",
        "Projector",
        "gen-projector",
        Default::default(),
        None,
    )
    .unwrap();
    // No patch yet: the empty hint over an empty grid to drop palette devices on.
    let html = render(true, Some(serde_json::to_string(&g).unwrap()));
    assert!(html.contains("diagram-empty"), "{html}");
    assert!(html.contains("diagram-grid") && html.contains("diagram-palette"), "{html}");
    gear_link::patch(&mut g, end("CAM", "SDI-OUT"), end("PRJ", "SDI-IN"), "V1").unwrap();
    gear_link::patch(&mut g, end("CAM", "LAN"), end("PRJ", "LAN"), "N1").unwrap();
    let html = render(true, Some(serde_json::to_string(&g).unwrap()));
    assert!(html.contains("diagram-svg"), "{html}");
    assert!(
        html.contains("diagram-tab-VIDEO") && html.contains("diagram-tab-NETWORK"),
        "{html}"
    );
    assert!(
        html.contains("diagram-node-CAM") && html.contains("diagram-node-PRJ"),
        "{html}"
    );
    assert!(html.contains("port-CAM-SDI-OUT") && html.contains("diagram-delete"), "{html}");
}

#[test]
fn a_hand_placed_device_shows_the_reset_button_and_moves_the_canvas() {
    use cablepath_library::gear_link;
    let end = |i: &str, p: &str| End {
        item: i.into(),
        port: p.into(),
    };
    let mut g = Gear::default();
    gear_link::place_device(
        &mut g,
        "CAM",
        "Camera",
        "gen-sdi-camera",
        Default::default(),
        None,
    )
    .unwrap();
    gear_link::place_device(
        &mut g,
        "PRJ",
        "Projector",
        "gen-projector",
        Default::default(),
        None,
    )
    .unwrap();
    gear_link::patch(&mut g, end("CAM", "SDI-OUT"), end("PRJ", "SDI-IN"), "V1").unwrap();
    let auto = render(true, Some(serde_json::to_string(&g).unwrap()));
    assert!(!auto.contains("diagram-reset"), "{auto}");
    g.set_diagram_pos("VIDEO", "PRJ", 1900, 40).unwrap();
    let pinned = render(true, Some(serde_json::to_string(&g).unwrap()));
    assert!(pinned.contains("diagram-reset"), "{pinned}");
    assert!(pinned.contains("viewBox=\"0 0 2066"), "{pinned}");
}

#[test]
fn the_electrical_load_is_shown_and_unknown_is_not_zero() {
    use cablepath_gear::{Dir as D, Port, PowerSpec};
    let mut g = Gear::default();
    g.add_item("DIST", "Distro").unwrap();
    g.add_item("LED", "LED wall").unwrap();
    let p = |id: &str, dir| Port {
        id: id.into(),
        label: id.into(),
        signal: "Alimentation".into(),
        dir,
        connector: "IEC".into(),
    };
    g.add_module("DIST", "P", vec![p("OUT", D::Out)]).unwrap();
    g.add_module("LED", "P", vec![p("IN", D::In)]).unwrap();
    g.add_patch(
        End {
            item: "DIST".into(),
            port: "OUT".into(),
        },
        End {
            item: "LED".into(),
            port: "IN".into(),
        },
        "",
    )
    .unwrap();
    let spec = |d, c| PowerSpec {
        draw_w: d,
        capacity_w: c,
        source: "synthetic".into(),
    };
    g.items[0].power = Some(spec(None, Some(1000)));
    let unknown = render(true, Some(serde_json::to_string(&g).unwrap()));
    assert!(unknown.contains("power-load-DIST"), "{unknown}");
    assert!(
        unknown.contains("Inconnue") && unknown.contains("LED"),
        "{unknown}"
    );
    g.items[1].power = Some(spec(Some(250), None));
    let known = render(true, Some(serde_json::to_string(&g).unwrap()));
    assert!(known.contains("250 W / 1000 W"), "{known}");
    assert!(known.contains("25.0 %"), "{known}");
}

#[test]
fn a_device_shows_where_the_rack_and_case_pages_put_it() {
    use cablepath_desktop_ui::gear_ui::placement_text;
    use cablepath_gear::Gear;
    use cablepath_gearlist::{Content, GearList};
    use cablepath_rack::{Content as RC, Face, Placement, Racks};
    let mut g = Gear::default();
    g.add_item("e2", "E2").unwrap();
    g.add_item("lone", "Lone").unwrap();
    let mut racks = Racks::default();
    racks.add_rack("r1", "A", 42).unwrap();
    racks
        .place("r1", Placement { id: "p1".into(), content: RC::Device("e2".into()), face: Face::Front, ru: 3, height: 3, parts: 2, slot: 1 }, &g)
        .unwrap();
    let mut list = GearList::default();
    list.add_case("c2", "Case 2", "").unwrap();
    list.add_line("c2", Content::Device("e2".into()), 1, &g).unwrap();
    let t = placement_text(&racks, &list, "e2");
    assert!(t.contains("A") && t.contains("3 U") && t.contains("5 U") && t.contains("2/2") && t.contains("Case 2"), "{t}");
    assert_eq!(placement_text(&racks, &list, "lone"), "");
}

#[test]
fn palette_groups_by_department_and_drop_spot_snaps() {
    use cablepath_desktop_ui::diagram_ui::{drop_spot, next_free_spot};
    use cablepath_desktop_ui::gear_catalog::{dept_of, entries, grouped};
    let all = entries(&[]);
    let groups = grouped(&all, "", "");
    let keys: Vec<&str> = groups.iter().map(|g| g.0).collect();
    assert!(keys.contains(&"video") && keys.contains(&"network"), "{keys:?}");
    // Every entry lands in exactly one department.
    assert_eq!(groups.iter().map(|g| g.1.len()).sum::<usize>(), all.len());
    for (d, rows) in &groups {
        assert!(rows.iter().all(|e| dept_of(e.kind) == *d));
    }
    assert!(grouped(&all, "", "audio").iter().all(|g| g.0 == "audio"));
    assert!(grouped(&all, "zzz-no-such-device", "").is_empty());
    // Centred on the pointer (150x44 node), snapped to 10, never negative.
    assert_eq!(drop_spot(400.0, 200.0), (330, 180));
    assert_eq!(drop_spot(5.0, 5.0), (0, 0));
    let mut pins = std::collections::BTreeMap::new();
    assert_eq!(next_free_spot(None), (20, 20));
    pins.insert("A".to_string(), (20, 20));
    assert_ne!(next_free_spot(Some(&pins)), (20, 20));
}

#[test]
fn a_locked_device_says_so_and_offers_to_unlock_it_and_its_area() {
    let mut g: Gear = serde_json::from_str(&rig()).unwrap();
    for i in &mut g.items {
        i.group = "FOH".into();
    }
    let html = render(true, Some(serde_json::to_string(&g).unwrap()));
    assert!(html.contains("data-testid=\"gear-lock\""), "{html}");
    assert!(!html.contains("data-testid=\"gear-locked\""), "{html}");
    assert!(html.contains("Verrouiller la zone FOH"), "{html}");
    g.set_area_locked("FOH", true);
    let html = render(true, Some(serde_json::to_string(&g).unwrap()));
    assert!(html.contains("data-testid=\"gear-locked\""), "{html}");
    assert!(html.contains("Déverrouiller la zone FOH"), "{html}");
}

#[test]
fn a_library_device_offers_to_correct_its_model_for_every_project() {
    let mut g = Gear::default();
    cablepath_library::gear_link::place_device(
        &mut g,
        "CAM1",
        "Cam 1",
        "gen-sdi-camera",
        Default::default(),
        None,
    )
    .unwrap();
    let html = render(true, Some(serde_json::to_string(&g).unwrap()));
    assert!(html.contains("data-testid=\"gear-libfix\""), "{html}");
    assert!(html.contains("data-testid=\"libfix-save\""), "{html}");
    // a hand-typed device has no library model to correct
    let html = render(true, Some(rig()));
    assert!(!html.contains("data-testid=\"gear-libfix\""), "{html}");
}

#[test]
fn identity_physical_detail_and_standards_fields_are_on_the_page() {
    let mut g = Gear::default();
    g.add_item("P1", "Processor").unwrap();
    // SSR does not print input values, so this checks the fields exist; the values and the
    // "not stated stays empty" rule are covered in the gear crate tests.
    let html = render(true, Some(serde_json::to_string(&g).unwrap()));
    for id in [
        "gear-f-serial",
        "gear-f-asset",
        "gear-f-firmware",
        "gear-f-weight",
        "gear-f-depth",
        "gear-f-rack-u",
        "gear-f-clear-rear",
        "gear-f-cooling",
        "gear-standards",
        "gear-std-ndi",
        "gear-std-dante",
    ] {
        assert!(html.contains(id), "{id} missing: {html}");
    }
}

#[test]
fn a_group_gets_a_frame_in_the_diagram_and_undo_starts_disabled() {
    use cablepath_gear::{Dir, numbered_ports};
    let mut g = Gear::default();
    for (id, grp) in [("A", "FOH"), ("B", "FOH"), ("C", "")] {
        g.add_item(id, id).unwrap();
        g.items.iter_mut().find(|i| i.id == id).unwrap().group = grp.into();
    }
    let o = numbered_ports("OUT", 1, "SDI", Dir::Out, "BNC").unwrap();
    let i = numbered_ports("IN", 1, "SDI", Dir::In, "BNC").unwrap();
    g.add_module("A", "o", o).unwrap();
    g.add_module("B", "i", i).unwrap();
    for (id, x) in [("A", 20), ("B", 400), ("C", 700)] {
        g.set_diagram_pos("MASTER", id, x, 20).unwrap();
    }
    let html = render(true, Some(serde_json::to_string(&g).unwrap()));
    assert!(html.contains("diagram-frame-FOH"), "{html}");
    assert!(!html.contains("diagram-frame-Stage"));
    let at = html.find("data-testid=\"diagram-undo\"").unwrap();
    let tag = &html[at..at + html[at..].find('>').unwrap()];
    assert!(tag.contains("disabled"), "{tag}");
}

#[test]
fn the_device_list_has_categories_search_and_a_group_filter() {
    let mut g = Gear::default();
    g.add_item("SB", "Stage box").unwrap();
    g.add_item("CON", "Console").unwrap();
    g.items[0].group = "Audio".into();
    let html = render(true, Some(serde_json::to_string(&g).unwrap()));
    assert!(html.contains("gear-search") && html.contains("gear-filter"), "{html}");
    // One category for the typed group, one for the device without a group.
    assert_eq!(html.matches("data-testid=\"gear-cat\"").count(), 2, "{html}");
    assert!(html.contains("gear-item-SB") && html.contains("gear-item-CON"), "{html}");
}
