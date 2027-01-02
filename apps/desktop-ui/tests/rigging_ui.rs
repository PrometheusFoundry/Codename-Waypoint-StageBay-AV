//! Rigging page and AV OFFICE card (SSR): no project, saved setups with results, the
//! unresolved cases and the proposed notice.
use cablepath_desktop_ui::gear_ui::GearSection;
use cablepath_desktop_ui::project_ui::ProjectCtl;
use cablepath_desktop_ui::rigging_ui::RiggingSection;
use cablepath_desktop_ui::workspace_state::{Section, Space};
use cablepath_domain::Length;
use cablepath_rigging::load::{Distribution, Group, Hoist, LoadItem};
use cablepath_rigging::project::{ProjectorSetup, RiggingProject};
use cablepath_rigging::projector::{Aspect, Lens};
use leptos::prelude::*;

fn mm(v: i64) -> Length {
    Length::from_um(v * 1000)
}

fn doc() -> String {
    let p = RiggingProject {
        projectors: vec![ProjectorSetup {
            label: "FOH projector".into(),
            lens: Lens {
                name: "Synthetic 1.5-2.0".into(),
                throw_min_milli: 1500,
                throw_max_milli: 2000,
                shift_up_milli: None,
                shift_down_milli: None,
                shift_side_milli: None,
                source: "synthetic".into(),
            },
            aspect: Aspect::SIXTEEN_NINE,
            distance: mm(7500),
            wanted_width: mm(4000),
            offset_up_um: 0,
            offset_side_um: 0,
        }],
        groups: vec![Group {
            label: "Truss A".into(),
            items: vec![LoadItem {
                label: "Fixture".into(),
                weight_g: None,
                quantity: 2,
                position: mm(1000),
                source: String::new(),
            }],
            hoists: vec![Hoist {
                label: "H1".into(),
                position: mm(0),
                wll_g: None,
            }],
            factor_milli: 1250,
            distribution: Distribution::Statics,
        }],
        ..Default::default()
    };
    serde_json::to_string(&p).unwrap()
}

fn render(open: bool, d: Option<String>) -> String {
    let _ = any_spawner::Executor::init_futures_executor();
    let owner = Owner::new();
    owner.set();
    let ctl = ProjectCtl::inert(open, true);
    ctl.rigging.set(d);
    view! { <RiggingSection ctl=Some(ctl).filter(|c| c.open.get_untracked()) /> }.to_html()
}

#[test]
fn page_is_reachable_from_the_video_workspace() {
    assert!(Space::VideoLed.sections().contains(&Section::Rigging));
}

#[test]
fn without_a_project_it_asks_to_open_one() {
    assert!(render(false, None).contains("rigging-no-project"));
}

#[test]
fn a_projector_shows_its_drawing_and_an_unpublished_shift_stays_open() {
    let html = render(true, Some(doc()));
    // 7.5 m / 4 m = 1.875, within 1.5 to 2.0.
    assert!(html.contains("1,88:1") || html.contains("1,87:1"), "{html}");
    assert!(html.contains("rig-projector-result") && html.contains("rig-draw-projector"));
    assert!(html.contains("dans la plage"));
    // The image is centred: no shift is used, so an unpublished limit does not matter.
    assert!(html.contains("image centr\u{e9}e"), "{html}");
    // Both setups are in the lists, the group as unresolved.
    assert!(html.contains("rig-projector-0") && html.contains("rig-group-0"));
    assert!(html.contains("non r\u{e9}solu"), "{html}");

    let moved = doc().replace("\"offset_up_um\":0", "\"offset_up_um\":500000");
    let html = render(true, Some(moved));
    assert!(
        html.contains("NON R\u{c9}SOLU : limite de l\u{2019}objectif"),
        "{html}"
    );
}

#[test]
fn a_group_names_what_is_missing_and_gives_no_figure() {
    let mut p: RiggingProject = serde_json::from_str(&doc()).unwrap();
    p.projectors.clear();
    let html = render(true, Some(serde_json::to_string(&p).unwrap()));
    assert!(html.contains("rig-load-unresolved"), "{html}");
    assert!(html.contains("poids de Fixture"), "{html}");
    assert!(html.contains("rig-draw-group") && html.contains("poids inconnu"));
    // No weight, so no total and no load on the hoist.
    assert!(!html.contains(" kg<"), "{html}");
    // The load notice is shown, marked as proposed wording.
    assert!(html.contains("rig-notice") && html.contains("rig-notice-status"));
}

#[test]
fn a_setup_with_only_a_name_is_unresolved() {
    let mut p: RiggingProject = serde_json::from_str(&doc()).unwrap();
    p.groups.clear();
    let one = &mut p.projectors[0];
    one.distance = mm(0);
    one.lens.throw_min_milli = 0;
    let html = render(true, Some(serde_json::to_string(&p).unwrap()));
    assert!(html.contains("rig-fit-unresolved"), "{html}");
    assert!(html.contains("<li>distance</li>"), "{html}");
    assert!(html.contains("rapport de projection"), "{html}");
    assert!(!html.contains("largeur d\u{2019}image</li>"), "{html}");
    assert!(!html.contains("rig-draw-projector"));
}

#[test]
fn empty_project_shows_the_ways_in_and_no_notice() {
    let html = render(true, None);
    assert!(html.contains("rig-add-projector") && html.contains("rig-add-group"));
    assert!(!html.contains("rig-notice"));
}

#[test]
fn gear_page_has_no_avoffice_import_button() {
    let ctl = ProjectCtl::inert(true, true);
    let html = view! { <GearSection ctl=Some(ctl) /> }.to_html();
    assert!(
        !html.contains("avo-import") && !html.contains("avo-pick"),
        "{html}"
    );
}

#[test]
fn the_avoffice_review_names_what_it_adds_and_what_it_leaves_out() {
    use cablepath_app_dto::{AvofficeItemDto, AvofficePatchDto, AvofficePreviewDto};
    use cablepath_desktop_ui::avoffice_ui::AvofficeReview;
    let owner = Owner::new();
    owner.set();
    let item = |id: &str, name: &str, ports| AvofficeItemDto {
        id: id.into(),
        name: name.into(),
        ports,
    };
    let pv = AvofficePreviewDto {
        new_items: vec![item("a", "Switch A", 24), item("b", "Console B", 32)],
        already_present: vec!["c".into()],
        patches: vec![AvofficePatchDto {
            from: "Switch A 1".into(),
            to: "Console B 2".into(),
        }],
        rejected: vec![("w9".into(), "port inconnu".into())],
        ports_without_signal: 56,
        racks: vec![item("avo-rack-1", "Baie FOH", 16)],
        networks: vec![item("avo-net-1", "Dante 10.0.2.0/24", 0)],
        networks_assumed_24: vec!["avo-net-1".into()],
        slots_unplaced: vec!["Console B : hauteur inconnue".into()],
        walls: vec![item("avo-screen-1", "Mur central, 8 \u{d7} 4", 2)],
        ..Default::default()
    };
    let html = view! { <AvofficeReview pv=pv skip=RwSignal::new(Vec::new()) /> }.to_html();
    if let Ok(p) = std::env::var("AVO_HTML") {
        std::fs::write(p, &html).unwrap();
    }
    for t in [
        "Switch A",
        "24 ports",
        "Baie FOH",
        "16 U",
        "avo-assumed24",
        "avo-wall-removed",
        "port inconnu",
        "hauteur inconnue",
        "avo-nosignal",
        "avo-present",
    ] {
        assert!(html.contains(t), "{t}: {html}");
    }
    assert!(!html.contains("avo-nothing"));
    let html = view! { <AvofficeReview pv=AvofficePreviewDto::default() skip=RwSignal::new(Vec::new()) /> }.to_html();
    assert!(
        html.contains("avo-nothing") && !html.contains("avo-skip"),
        "{html}"
    );
}
