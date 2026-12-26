//! The pop-up that asks which department a finished cable belongs to (SSR).
#![recursion_limit = "512"]
use cablepath_app_dto::CableDepartmentDto;
use cablepath_desktop_ui::department_ui::{DeptChoice, DepartmentPrompt};
use cablepath_desktop_ui::workspace_state::Workspace;
use leptos::prelude::*;

fn d(key: &str, name: &str, color: &str) -> CableDepartmentDto {
    CableDepartmentDto {
        key: key.into(),
        name_fr: name.into(),
        name_en: name.into(),
        color: color.into(),
        visible: true,
    }
}

#[test]
fn one_coloured_button_per_department_and_an_other_button() {
    let owner = Owner::new();
    owner.with(|| {
        let ws = Workspace::new();
        ws.departments.set(vec![
            d("electrical", "Electricity", "#f2c94c"),
            d("audio", "Sound", "#ff5c5c"),
            d("pyro", "Pyro", "#ff8800"),
        ]);
        let html = view! {
            <DepartmentPrompt ws=ws on_choose=Callback::new(|_: DeptChoice| {}) />
        }
        .to_html();
        assert_eq!(html.matches("data-testid=\"dept-choice\"").count(), 3);
        assert!(html.contains("data-dept=\"pyro\""));
        assert!(html.contains("#ff8800"));
        assert!(html.contains("data-testid=\"dept-other\""));
        // Hidden until a cable is finished.
        assert!(html.contains("hidden"));
        // The free-text field only shows after "Other" is pressed.
        assert!(!html.contains("dept-other-name"));
    });
}
