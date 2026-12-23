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
fn saved_setups_show_results_and_missing_weights_stay_unresolved() {
    let html = render(true, Some(doc()));
    // 7.5 m / 4 m = 1.875 : within 1.5 to 2.0
    assert!(html.contains("1,88:1") || html.contains("1,87:1"), "{html}");
    assert!(html.contains("rig-projector-result"));
    // Shift limits were not published: unresolved, never assumed.
    assert!(html.contains("rig-shift"));
    assert!(html.contains("rig-load-unresolved"), "{html}");
    // The load notice is shown, marked as proposed wording.
    assert!(html.contains("rig-notice") && html.contains("rig-notice-status"));
}

#[test]
fn empty_project_shows_forms_and_no_notice() {
    let html = render(true, None);
    assert!(html.contains("rig-add-projector") && html.contains("rig-add-group"));
    assert!(!html.contains("rig-notice"));
}

#[test]
fn gear_page_carries_the_avoffice_import() {
    let ctl = ProjectCtl::inert(true, true);
    let html = view! { <GearSection ctl=Some(ctl) /> }.to_html();
    assert!(
        html.contains("avo-import") && html.contains("avo-pick"),
        "{html}"
    );
}
