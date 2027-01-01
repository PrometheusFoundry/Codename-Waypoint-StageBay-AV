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
