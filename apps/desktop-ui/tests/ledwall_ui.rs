//! Video & LED workspace (SSR): no project, no LED data yet, a saved project, an unreadable one.
use cablepath_desktop_ui::ledwall_ui::VideoLedWorkspace;
use cablepath_desktop_ui::project_ui::ProjectCtl;
use leptos::prelude::*;

fn json() -> String {
    let panel = cablepath_ledwall::catalog::panel_named("Unilumin UPAD IV 2.6").unwrap();
    let mut wall = cablepath_ledwall::Wall::new("Main Wall", 0, 16, 8);
    wall.processor = None;
    serde_json::to_string(&cablepath_ledwall::LedProject {
        name: "synthetic".into(),
        panel_types: vec![panel],
        walls: vec![wall],
        ..Default::default()
    })
    .unwrap()
}

fn render(open: bool, led: Option<String>) -> String {
    let ctl = ProjectCtl::inert(open, true);
    ctl.led_project.set(led);
    view! { <VideoLedWorkspace ctl=Some(ctl).filter(|c| c.open.get_untracked()) /> }.to_html()
}

#[test]
fn without_a_project_it_asks_to_open_one() {
    let html = render(false, None);
    assert!(html.contains("led-no-project"), "{html}");
    assert!(!html.contains("led-map"));
}

#[test]
fn a_project_without_led_data_offers_a_starting_point() {
    let html = render(true, None);
    assert!(html.contains("led-create"), "{html}");
    assert!(!html.contains("led-map"));
}

#[test]
fn a_saved_wall_shows_its_map_totals_and_a_missing_processor() {
    let html = render(true, Some(json()));
    assert!(html.contains("led-map"), "{html}");
    // 16 x 8 panels at 500 mm = 8 m x 4 m; the planner's own numbers, not typed here.
    assert!(html.contains("128"), "panel total: {html}");
    assert!(
        html.contains("led-findings"),
        "no processor must be reported: {html}"
    );
    assert!(html.contains("Main Wall \u{b7} "), "{html}");
}

#[test]
fn unreadable_saved_text_is_reported_not_hidden() {
    let html = render(true, Some("{\"walls\": 3}".into()));
    assert!(html.contains("led-bad"), "{html}");
}
