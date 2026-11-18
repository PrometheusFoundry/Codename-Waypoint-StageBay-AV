//! Inline SVG icons: 16 px, `currentColor`, 1.75 stroke. Attributes only, so
//! the `style-src 'self'` CSP is respected.

use leptos::prelude::*;

fn icon(paths: &'static [&'static str]) -> impl IntoView {
    let paths = paths
        .iter()
        .map(|d| view! { <path d=*d></path> })
        .collect_view();
    view! {
        <svg class="icon" width="16" height="16" viewBox="0 0 24 24" fill="none"
            stroke="currentColor" stroke-width="1.75" stroke-linecap="round"
            stroke-linejoin="round" aria-hidden="true" focusable="false">
            {paths}
        </svg>
    }
}

pub fn brand() -> impl IntoView {
    icon(&[
        "M4 18a2 2 0 1 0 4 0 2 2 0 1 0-4 0",
        "M16 6a2 2 0 1 0 4 0 2 2 0 1 0-4 0",
        "M6 16c0-6 12-2 12-8",
    ])
}

pub fn pen() -> impl IntoView {
    icon(&["M12 20h9", "M16.5 3.5a2.12 2.12 0 0 1 3 3L7 19l-4 1 1-4Z"])
}

pub fn check() -> impl IntoView {
    icon(&["M20 6 9 17l-5-5"])
}

pub fn undo() -> impl IntoView {
    icon(&["M9 14 4 9l5-5", "M20 20v-7a4 4 0 0 0-4-4H4"])
}

pub fn close() -> impl IntoView {
    icon(&["M18 6 6 18", "m6 6 12 12"])
}

pub fn chevron_up() -> impl IntoView {
    icon(&["m18 15-6-6-6 6"])
}

pub fn chevron_down() -> impl IntoView {
    icon(&["m6 9 6 6 6-6"])
}

pub fn search() -> impl IntoView {
    icon(&["M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14Z", "m21 21-4.3-4.3"])
}

pub fn folder() -> impl IntoView {
    icon(&[
        "M4 20h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.7-.9l-.8-1.2A2 2 0 0 0 7.9 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z",
    ])
}

pub fn map() -> impl IntoView {
    icon(&["M3 6l6-3 6 3 6-3v15l-6 3-6-3-6 3Z", "M9 3v15", "M15 6v15"])
}

pub fn dashboard() -> impl IntoView {
    icon(&[
        "M3 3h7v9H3Z",
        "M14 3h7v5h-7Z",
        "M14 12h7v9h-7Z",
        "M3 16h7v5H3Z",
    ])
}

pub fn table() -> impl IntoView {
    icon(&["M3 5h18v14H3Z", "M3 10h18", "M3 15h18", "M9 5v14"])
}

pub fn report() -> impl IntoView {
    icon(&[
        "M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9Z",
        "M14 3v6h6",
        "M8 13h8",
        "M8 17h5",
    ])
}

pub fn sliders() -> impl IntoView {
    icon(&[
        "M4 6h10", "M18 6h2", "M4 12h4", "M12 12h8", "M4 18h12", "M20 18h0", "M14 4v4", "M8 10v4",
        "M16 16v4",
    ])
}

pub fn chevron_left() -> impl IntoView {
    icon(&["m15 18-6-6 6-6"])
}
