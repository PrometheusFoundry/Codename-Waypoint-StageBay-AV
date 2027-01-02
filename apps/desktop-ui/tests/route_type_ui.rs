//! Route type picker (ADR-0022): helpers, bulk bar and new-cable pop-up (SSR).
#![recursion_limit = "512"]
use cablepath_desktop_ui::department_ui::{DepartmentPrompt, DeptChoice};
use cablepath_desktop_ui::route_type_ui::*;
use cablepath_desktop_ui::workspace_state::Workspace;
use leptos::prelude::*;

#[test]
fn a_choice_maps_to_the_value_the_core_takes() {
    assert_eq!(route_type_of(""), None);
    assert_eq!(route_type_of(CLEAR_ROUTE_TYPE), None);
    assert_eq!(route_type_of("other"), None);
    assert_eq!(route_type_of("tray").as_deref(), Some("tray"));
    assert_eq!(
        route_type_of("other:Plafond").as_deref(),
        Some("other:Plafond")
    );
    // The keys are the core's (ADR-0022).
    assert_eq!(
        ROUTE_TYPE_KEYS,
        ["tray", "conduit", "rack_to_rack", "room_to_room"]
    );
    assert_eq!(route_type_label("other:Plafond"), "Plafond");
}

#[test]
fn the_picker_offers_the_four_types_other_and_optionally_clear() {
    Owner::new().with(|| {
        let choice = RwSignal::new(String::new());
        let html =
            view! { <RouteTypePicker choice=choice disabled=false allow_clear=true testid="t" /> }
                .to_html();
        for k in ROUTE_TYPE_KEYS {
            assert!(html.contains(&format!("value=\"{k}\"")), "{k}");
        }
        assert!(html.contains("value=\"other\""), "{html}");
        assert!(html.contains("Retirer le type de parcours"), "{html}");
        assert!(!html.contains("t-other"), "free text stays hidden: {html}");
        let html =
            view! { <RouteTypePicker choice=choice disabled=false allow_clear=false testid="t" /> }
                .to_html();
        assert!(!html.contains("Retirer le type de parcours"));
        choice.set("other:Plafond".into());
        let html =
            view! { <RouteTypePicker choice=choice disabled=false allow_clear=false testid="t" /> }
                .to_html();
        assert!(html.contains("data-testid=\"t-other\""), "{html}");
    });
}

#[test]
fn the_new_cable_popup_and_the_bulk_bar_carry_the_picker() {
    Owner::new().with(|| {
        let ws = Workspace::new();
        let html = view! { <DepartmentPrompt ws=ws on_choose=Callback::new(|_: DeptChoice| {}) /> }
            .to_html();
        assert!(html.contains("data-testid=\"trace-route-type\""), "{html}");
        use cablepath_desktop_ui::components::{BulkBar, TakeoffCtl};
        let sel = RwSignal::new(vec![]);
        let html =
            view! { <BulkBar entries=vec![] selection=sel ctl=TakeoffCtl::inert() types=vec![] /> }
                .to_html();
        assert!(
            html.contains("data-testid=\"tk-bulk-route-type\""),
            "{html}"
        );
        assert!(
            html.contains("data-testid=\"tk-bulk-route-type-assign\""),
            "{html}"
        );
    });
}
