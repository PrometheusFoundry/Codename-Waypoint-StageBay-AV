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

/// The StageBay mark (same drawing as `assets/brand/cablepath-icon-small.svg`,
/// flat colours so no gradient ids can clash). It carries its own navy tile.
pub fn brand() -> impl IntoView {
    view! {
        <svg class="brand-mark" width="26" height="26" viewBox="0 0 1024 1024"
            aria-hidden="true" focusable="false">
            <rect x="16" y="16" width="992" height="992" rx="208" fill="#132131"
                stroke="#3a5574" stroke-width="32"></rect>
            <path d="M800 252H430A200 200 0 0 0 230 452V572A200 200 0 0 0 430 772H800"
                fill="none" stroke="#24c2f5" stroke-width="72"></path>
            <path d="M600 252H430A200 200 0 0 0 230 452V572A200 200 0 0 0 430 772H600"
                fill="none" stroke="#dcebff" stroke-width="164" stroke-linecap="round"></path>
            <circle cx="800" cy="252" r="104" fill="#24c2f5"></circle>
            <circle cx="800" cy="772" r="104" fill="#24c2f5"></circle>
        </svg>
    }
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

pub fn clock() -> impl IntoView {
    icon(&["M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z", "M12 7v5l3 2"])
}

pub fn chevron_left() -> impl IntoView {
    icon(&["m15 18-6-6 6-6"])
}

pub fn select() -> impl IntoView {
    icon(&["m4 4 7 16 2.5-6.5L20 11Z"])
}

pub fn pan() -> impl IntoView {
    icon(&[
        "M12 3v18",
        "M3 12h18",
        "m8 7 4-4 4 4",
        "m8 17 4 4 4-4",
        "m7 8-4 4 4 4",
        "m17 8 4 4-4 4",
    ])
}

pub fn route() -> impl IntoView {
    icon(&[
        "M4 18a2 2 0 1 0 4 0 2 2 0 1 0-4 0",
        "M16 6a2 2 0 1 0 4 0 2 2 0 1 0-4 0",
        "M8 18h5a3 3 0 0 0 3-3V8",
    ])
}

pub fn zoom_in() -> impl IntoView {
    icon(&[
        "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14Z",
        "m21 21-4.3-4.3",
        "M11 8v6",
        "M8 11h6",
    ])
}

pub fn zoom_out() -> impl IntoView {
    icon(&[
        "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14Z",
        "m21 21-4.3-4.3",
        "M8 11h6",
    ])
}

pub fn fit() -> impl IntoView {
    icon(&["M4 9V4h5", "M20 9V4h-5", "M4 15v5h5", "M20 15v5h-5"])
}

pub fn layers() -> impl IntoView {
    icon(&["m12 3 9 5-9 5-9-5Z", "m3 13 9 5 9-5"])
}

pub fn ruler() -> impl IntoView {
    icon(&[
        "M3 17 17 3l4 4L7 21Z",
        "m7 13 2 2",
        "m10 10 2 2",
        "m13 7 2 2",
    ])
}

pub fn annotate() -> impl IntoView {
    icon(&["M5 6V4h14v2", "M12 4v16", "M9 20h6"])
}

pub fn help() -> impl IntoView {
    icon(&[
        "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z",
        "M9.5 9.5a2.5 2.5 0 1 1 3.5 2.3c-.7.4-1 .9-1 1.7",
        "M12 17h0",
    ])
}

pub fn filter() -> impl IntoView {
    icon(&["M3 5h18l-7 8v6l-4-2v-4Z"])
}

pub fn download() -> impl IntoView {
    icon(&["M12 3v12", "m7 10 5 5 5-5", "M4 20h16"])
}

pub fn chevron_right() -> impl IntoView {
    icon(&["m9 18 6-6-6-6"])
}

pub fn panel_left() -> impl IntoView {
    icon(&["M3 4h18v16H3Z", "M9 4v16"])
}

pub fn cable() -> impl IntoView {
    icon(&["M5 19 19 5", "M5 19h4", "M15 5h4v4"])
}

pub fn file_plus() -> impl IntoView {
    icon(&[
        "M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9Z",
        "M14 3v6h6",
        "M12 12v6",
        "M9 15h6",
    ])
}

pub fn upload() -> impl IntoView {
    icon(&["M12 15V3", "m7 8 5-5 5 5", "M4 20h16"])
}

pub fn x_circle() -> impl IntoView {
    icon(&[
        "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z",
        "m15 9-6 6",
        "m9 9 6 6",
    ])
}

pub fn check_circle() -> impl IntoView {
    icon(&["M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z", "m8 12 3 3 5-6"])
}

pub fn minus_circle() -> impl IntoView {
    icon(&["M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z", "M8 12h8"])
}

pub fn alert_triangle() -> impl IntoView {
    icon(&[
        "M10.3 3.9 1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0Z",
        "M12 9v4",
        "M12 17h.01",
    ])
}

pub fn plus() -> impl IntoView {
    icon(&["M12 5v14", "M5 12h14"])
}

pub fn minus() -> impl IntoView {
    icon(&["M5 12h14"])
}

pub fn panel_bottom() -> impl IntoView {
    icon(&[
        "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2Z",
        "M3 14h18",
    ])
}

pub fn panel_right() -> impl IntoView {
    icon(&[
        "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2Z",
        "M15 3v18",
    ])
}

pub fn gear() -> impl IntoView {
    icon(&[
        "M12 8.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7Z",
        "M12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3M5.3 5.3l2.1 2.1M16.6 16.6l2.1 2.1M5.3 18.7l2.1-2.1M16.6 7.4l2.1-2.1",
    ])
}

/// A media server: stacked frames with a play mark.
pub fn play_stack() -> impl IntoView {
    icon(&["M3 7h18v12H3Z", "M6 4h12", "m10.5 10.5 4 2.5-4 2.5Z"])
}

/// A network: one node feeding two.
pub fn network() -> impl IntoView {
    icon(&[
        "M9 3h6v5H9Z",
        "M3 16h6v5H3Z",
        "M15 16h6v5h-6Z",
        "M12 8v4M6 16v-4h12v4",
    ])
}

/// An LED wall: a tiled screen.
pub fn led_wall() -> impl IntoView {
    icon(&["M3 5h18v14H3Z", "M9 5v14M15 5v14M3 12h18"])
}

/// A signal diagram: boxes joined by a line.
pub fn diagram() -> impl IntoView {
    icon(&["M3 5h7v5H3Z", "M14 14h7v5h-7Z", "M10 7.5h7.5V14"])
}
