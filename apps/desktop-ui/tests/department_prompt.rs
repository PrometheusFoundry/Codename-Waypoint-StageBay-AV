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

#[test]
fn the_regroup_list_shows_unassigned_cables_with_one_square_per_department() {
    use cablepath_desktop_ui::department_ui::DepartmentSorter;
    use cablepath_desktop_ui::project_ui::ProjectCtl;
    use cablepath_desktop_ui::workspace_state::DeptCable;
    let owner = Owner::new();
    owner.with(|| {
        let ws = Workspace::new();
        ws.departments.set(vec![
            d("electrical", "Electricity", "#f2c94c"),
            d("video", "Video", "#4da3ff"),
        ]);
        let c = |id: &str, dept: Option<&str>| DeptCable {
            id: id.into(),
            from: Some("A".into()),
            to: Some("B".into()),
            department: dept.map(str::to_string),
        };
        ws.dept_cables
            .set(vec![c("C-001", None), c("C-002", Some("video")), c("C-003", None)]);
        let html = view! { <DepartmentSorter ws=ws ctl=ProjectCtl::inert(true, true) /> }.to_html();
        // Default view: only the two unassigned cables, each with 2 squares,
        // plus the "all of these" row.
        assert_eq!(html.matches("data-testid=\"dept-sort-row\"").count(), 2);
        assert!(!html.contains("data-route=\"C-002\""));
        assert_eq!(html.matches("data-testid=\"dept-sq\"").count(), 2 * 2 + 2);
    });
}
