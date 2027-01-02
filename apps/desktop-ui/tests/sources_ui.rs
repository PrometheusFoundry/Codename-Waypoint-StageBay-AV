use cablepath_app_dto::{NdiSourceDto, NdiStatusDto};
use cablepath_desktop_ui::sources_ui::{
    SourceList, SourcesSection, address_text, picture_text, ratio_text, route_findings,
};
use cablepath_desktop_ui::workspace_state::{Section, Space};
use leptos::prelude::*;

fn list_html(status: NdiStatusDto) -> String {
    let owner = Owner::new();
    owner.with(|| {
        let status = RwSignal::new(status);
        view! { <SourceList status=status on_preview=Callback::new(|_| {}) /> }.to_html()
    })
}

#[test]
fn page_is_in_the_network_space_and_starts_off() {
    assert_eq!(Space::of(Section::Sources), Some(Space::Network));
    let owner = Owner::new();
    let html = owner.with(|| view! { <SourcesSection ctl=None /> }.to_html());
    assert!(html.contains("data-testid=\"ndi-off\""));
    assert!(html.contains("https://ndi.video"));
    assert!(html.contains("registered trademark of Vizrt NDI AB"));
}

#[test]
fn list_shows_announced_sources_only_when_on() {
    let source = NdiSourceDto {
        name: "STUDIO (Cam 1)".into(),
        host: "studio.local".into(),
        port: 5961,
        addresses: vec!["10.0.0.7".into()],
        seen_ago_s: 3,
    };
    assert_eq!(address_text(&source), "10.0.0.7:5961");
    let on = NdiStatusDto {
        on: true,
        card: String::new(),
        sources: vec![source.clone()],
    };
    let html = list_html(on);
    assert!(html.contains("STUDIO (Cam 1)") && html.contains("10.0.0.7:5961"));
    assert!(
        list_html(NdiStatusDto {
            on: true,
            ..Default::default()
        })
        .contains("ndi-none")
    );
    assert!(
        list_html(NdiStatusDto {
            sources: vec![source],
            ..Default::default()
        })
        .contains("ndi-off")
    );
}

#[test]
fn missing_source_is_only_reported_while_listening() {
    use cablepath_signalnet::{Destination, DestinationKind, Finding, RouteBook};
    let screens = vec![Destination {
        id: "LED".into(),
        name: "LED".into(),
        kind: DestinationKind::Screen,
    }];
    let mut book = RouteBook::default();
    book.set("LED", "CAM1");
    let off = NdiStatusDto::default();
    assert!(route_findings(&screens, &book, &off).is_empty());
    let on = NdiStatusDto {
        on: true,
        ..Default::default()
    };
    assert_eq!(
        route_findings(&screens, &book, &on),
        vec![Finding::SourceNotSeen {
            source: "CAM1".into(),
            destination: "LED".into()
        }]
    );
}

#[test]
fn preview_facts_give_size_ratio_rate_and_transparency() {
    let p = cablepath_app_dto::NdiPreviewDto {
        width: 1920,
        height: 1080,
        rate_num: 30000,
        rate_den: 1001,
        alpha: true,
        ..Default::default()
    };
    let text = picture_text(&p);
    assert!(text.starts_with("1920 \u{d7} 1080 (16:9)"), "{text}");
    assert!(text.contains("29.97"), "{text}");
    assert_eq!(ratio_text(0, 0), "");
}

/// The preview picture is a `data:` image; the app's security rule must let it
/// through (the browser test harness has no such rule).
#[test]
fn the_app_security_rule_allows_the_preview_picture() {
    let conf = include_str!("../../desktop-tauri/src-tauri/tauri.conf.json");
    assert!(conf.contains("img-src 'self' data:;"));
}

#[test]
fn mapped_levels_follow_the_saved_map_and_default_to_straight() {
    use cablepath_app_dto::NdiPreviewDto;
    use cablepath_desktop_ui::sources_ui::{map_finding_text, mapped_levels};
    use cablepath_signalnet::audiomap::Finding;
    use cablepath_signalnet::{AudioMap, RouteBook};
    let p = NdiPreviewDto {
        source: "CAM1".into(),
        sample_rate: 48000,
        channels: 2,
        levels_dbfs: vec![-10.0, -30.0],
        ..Default::default()
    };
    let mut book = RouteBook::default();
    let (map, lv) = mapped_levels(&book, &p).unwrap();
    assert_eq!(map.outputs.len(), 2);
    assert_eq!(lv, vec![-10.0, -30.0]);
    let mut m = AudioMap::straight(2);
    m.outputs[0].source = Some(2);
    m.outputs[0].gain_db = 6.0;
    m.outputs[1].mute = true;
    book.set_audio("CAM1", Some(m));
    assert_eq!(mapped_levels(&book, &p).unwrap().1, vec![-24.0, -90.0]);
    // No sound yet: nothing to show.
    assert!(mapped_levels(&book, &NdiPreviewDto::default()).is_none());
    assert!(
        map_finding_text(&Finding::SourceChannelMissing {
            output: "L".into(),
            channel: 3
        })
        .contains("canal 3")
    );
}

#[test]
fn output_state_has_words_and_monitors_reach_the_core() {
    use cablepath_app_dto::MonitorDto;
    use cablepath_desktop_ui::sources_ui::{core_monitors, output_text};
    use cablepath_signalnet::OutputState;
    assert_eq!(
        output_text(&OutputState::Ready {
            source: "CAM1".into(),
            monitor: "D1".into()
        }),
        "pr\u{ea}t pour D1"
    );
    assert_eq!(output_text(&OutputState::NoMonitor), "choisir un moniteur");
    assert!(output_text(&OutputState::NotAScreen).is_empty());
    let m = core_monitors(&[MonitorDto {
        id: "D1".into(),
        width: 1920,
        height: 1080,
        primary: true,
    }]);
    assert_eq!(
        (m[0].id.as_str(), m[0].width, m[0].height),
        ("D1", 1920, 1080)
    );
}
