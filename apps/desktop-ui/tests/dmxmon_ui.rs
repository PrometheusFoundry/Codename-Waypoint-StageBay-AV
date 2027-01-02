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

#[test]
fn fixture_names_sit_beside_the_channels_they_patch() {
    use cablepath_app_dto::FixtureDto;
    use cablepath_desktop_ui::dmxmon_ui::{channel_names, lit_text_named};
    let fx = |name: &str, protocol: &str, universe: i64, address: i64, attrs: &[&str]| FixtureDto {
        name: name.into(),
        protocol: protocol.into(),
        universe,
        address,
        attrs: attrs.iter().map(|a| (*a).to_owned()).collect(),
        ..Default::default()
    };
    let list = [
        fx("Wash 1", "sacn", 1, 1, &["Red", "Green"]),
        fx("Spot", "artnet", 1, 1, &["Dim"]),
        fx("Late", "sacn", 1, 511, &["A", "B", "C"]),
        fx("Other", "sacn", 2, 1, &["Dim"]),
    ];
    let names = channel_names(&list, "sACN", 1);
    assert_eq!(names.get(&1).unwrap(), "Wash 1 \u{b7} Red");
    assert_eq!(names.get(&2).unwrap(), "Wash 1 \u{b7} Green");
    assert_eq!(names.get(&512).unwrap(), "Late \u{b7} B");
    assert!(names.get(&513).is_none());
    assert_eq!(
        channel_names(&list, "Art-Net", 1).get(&1).unwrap(),
        "Spot \u{b7} Dim"
    );
    assert_eq!(
        lit_text_named(&[0, 7, 9], &names),
        "2:7 (Wash 1 \u{b7} Green)  3:9"
    );
}
