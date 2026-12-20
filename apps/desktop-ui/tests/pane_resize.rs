use cablepath_desktop_ui::pane_resize::*;
use leptos::prelude::*;

#[test]
fn widths_stay_between_the_limits_and_leave_room_for_the_centre() {
    assert_eq!(clamp_width(100.0, 180.0, 360.0, 1600.0, 300.0), 180.0);
    assert_eq!(clamp_width(900.0, 180.0, 360.0, 1600.0, 300.0), 360.0);
    assert_eq!(clamp_width(250.0, 180.0, 360.0, 1600.0, 300.0), 250.0);
    // Narrow window: 1000 - 300 - 420 = 280 left for this pane.
    assert_eq!(clamp_width(360.0, 180.0, 360.0, 1000.0, 300.0), 280.0);
    // Tiny window: the minimum wins over the centre reserve.
    assert_eq!(clamp_width(360.0, 180.0, 360.0, 600.0, 300.0), 180.0);
}

#[test]
fn the_handle_is_a_labelled_vertical_separator_with_its_value() {
    let w = RwSignal::new(SIDEBAR_DEFAULT);
    let other = Signal::derive(|| 300.0);
    let html = view! {
        <PaneResize width=w edge=Edge::Right min=SIDEBAR_MIN max=SIDEBAR_MAX
            default=SIDEBAR_DEFAULT other=other label="Resize" testid="sidebar-resize" />
    }
    .to_html();
    for want in [
        "role=\"separator\"",
        "aria-orientation=\"vertical\"",
        "tabindex=\"0\"",
        "aria-valuenow=\"232\"",
        "aria-valuemin=\"180\"",
        "on-right",
        "data-testid=\"sidebar-resize\"",
    ] {
        assert!(html.contains(want), "{want} missing in {html}");
    }
}
