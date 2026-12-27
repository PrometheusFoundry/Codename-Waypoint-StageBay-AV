use cablepath_app_dto::DmxUniverseDto;
use cablepath_desktop_ui::dmxmon_ui::{DmxMonitorSection, contested, lit_text};
use cablepath_desktop_ui::workspace_state::{Section, Space};
use leptos::prelude::*;

#[test]
fn page_is_in_the_network_space_and_starts_off() {
    assert_eq!(Space::of(Section::DmxMonitor), Some(Space::Network));
    let owner = Owner::new();
    let html = owner.with(|| view! { <DmxMonitorSection /> }.to_html());
    assert!(html.contains("data-testid=\"dmx-off\""));
}

#[test]
fn lit_channels_and_two_senders_on_one_universe() {
    assert_eq!(lit_text(&[0, 255, 0, 3]), "2:255  4:3");
    assert!(lit_text(&[1; 30]).ends_with("+6"));
    let u = |from: &str, universe| DmxUniverseDto {
        protocol: "sACN".into(),
        universe,
        from: from.into(),
        ..Default::default()
    };
    assert_eq!(
        contested(&[u("a", 1), u("b", 1), u("a", 2)]),
        vec![("sACN".to_owned(), 1)]
    );
}
