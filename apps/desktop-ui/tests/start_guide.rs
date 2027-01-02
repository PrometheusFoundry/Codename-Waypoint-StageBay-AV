//! The empty cable list tells a first-time user what to do, in order (SSR).
#![recursion_limit = "512"]
use cablepath_desktop_ui::components::RouteList;
use cablepath_desktop_ui::format::UnitMode;
use leptos::prelude::*;

#[test]
fn an_empty_cable_list_shows_the_five_steps() {
    let owner = Owner::new();
    owner.with(|| {
        let html = view! {
            <RouteList entries=Vec::new() selected=Signal::derive(|| None)
                on_select=Callback::new(|_: String| {})
                units=Signal::derive(|| UnitMode::FeetInches) />
        }
        .to_html();
        assert!(html.contains("data-testid=\"start-guide\""));
        assert_eq!(html.matches("<li").count(), 5, "{html}");
    });
}
