//! The pop-up that asks which department a finished cable belongs to (SSR).
#![recursion_limit = "512"]
use cablepath_app_dto::CableDepartmentDto;
use cablepath_desktop_ui::department_ui::{DepartmentPrompt, DeptChoice};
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
        ws.dept_cables.set(vec![
            c("C-001", None),
            c("C-002", Some("video")),
            c("C-003", None),
        ]);
        let html = view! { <DepartmentSorter ws=ws ctl=ProjectCtl::inert(true, true) /> }.to_html();
        // Default view: only the two unassigned cables, each with 2 squares,
        // plus the "all of these" row.
        assert_eq!(html.matches("data-testid=\"dept-sort-row\"").count(), 2);
        assert!(!html.contains("data-route=\"C-002\""));
        assert_eq!(html.matches("data-testid=\"dept-sq\"").count(), 2 * 2 + 2);
    });
}

#[test]
fn the_needs_page_shows_each_department_category_and_both_totals() {
    use cablepath_app_dto::needs::*;
    use cablepath_desktop_ui::needs_ui::CableNeedsView;
    let owner = Owner::new();
    owner.with(|| {
        let ws = Workspace::new();
        ws.departments.set(vec![d("video", "Video", "#4da3ff")]);
        let t = NeedsTotalsDto {
            cables: 3,
            measured: 2,
            sheet: 1,
            measured_um: Some(30_480_000),
            provisional_um: Some(15_240_000),
            ..Default::default()
        };
        let needs = CableNeedsDto {
            totals: t.clone(),
            departments: vec![NeedsDepartmentDto {
                key: Some("video".into()),
                totals: t.clone(),
                categories: vec![NeedsCategoryDto {
                    key: "sdi".into(),
                    name_fr: "SDI".into(),
                    name_en: "SDI".into(),
                    totals: t.clone(),
                    types: vec![NeedsTypeDto {
                        cable_type: Some("SDI 100'".into()),
                        totals: t.clone(),
                        stock: vec![NeedsStockDto {
                            catalog_revision: "r".into(),
                            length_um: 30_480_000,
                            measured: 2,
                            provisional: 1,
                        }],
                    }],
                }],
            }],
            findings: vec![NeedsFindingDto {
                code: "COUNT_MISMATCH".into(),
                cable_id: None,
                message: "x".into(),
            }],
            ..Default::default()
        };
        let html = view! { <CableNeedsView ws=ws needs=needs /> }.to_html();
        assert!(html.contains("data-dept=\"video\""));
        assert!(html.contains("data-category=\"sdi\""));
        assert_eq!(html.matches("data-testid=\"needs-type\"").count(), 1);
        assert!(html.contains("data-code=\"COUNT_MISMATCH\""));
        // Measured and provisional are two cells, both present.
        assert!(html.contains("100'") && html.contains("50'"), "{html}");
        assert!(html.contains("2 \u{d7} 100'"), "{html}");
    });
}

#[test]
fn the_needs_of_one_project_never_show_in_another() {
    use cablepath_app_dto::needs::CableNeedsDto;
    use cablepath_desktop_ui::needs_ui::NeedsCtl;
    let owner = Owner::new();
    owner.with(|| {
        let ctl = NeedsCtl {
            data: RwSignal::new(None),
            loading: RwSignal::new(false),
            export_note: RwSignal::new(None),
            project: RwSignal::new(String::new()),
            on_refresh: Callback::new(|()| {}),
            on_export: Callback::new(|_| {}),
        };
        ctl.project_seen("a");
        ctl.data.set(Some(Ok(CableNeedsDto::default())));
        ctl.export_note.set(Some(Ok("a.csv".into())));
        // An edit of the same project keeps the list until a refresh.
        ctl.project_seen("a");
        assert!(ctl.data.get_untracked().is_some());
        ctl.project_seen("b");
        assert!(ctl.data.get_untracked().is_none());
        assert!(ctl.export_note.get_untracked().is_none());
    });
}

#[test]
fn the_ceiling_form_checks_the_height_and_the_approval() {
    use cablepath_desktop_ui::project_ui::build_ceiling_input;
    // 10 ft = 3 048 000 µm; no approval is a pending rule, not an error.
    let ok = build_ceiling_input("10'", "", "").unwrap();
    assert_eq!(ok, (Some(3_048_000), None, None));
    let ok = build_ceiling_input("10'", "TD", "2026-12-26").unwrap();
    assert_eq!(
        ok,
        (
            Some(3_048_000),
            Some("TD".into()),
            Some("2026-12-26".into())
        )
    );
    assert!(build_ceiling_input("10'", "TD", "").is_err());
    assert!(build_ceiling_input("10'", "TD", "26/12/2026").is_err());
    assert!(build_ceiling_input("0'", "", "").is_err());
    assert!(build_ceiling_input("abc", "", "").is_err());
}

#[test]
fn the_bar_says_what_the_next_cable_is_for_and_sections_list_under_their_department() {
    use cablepath_app_dto::CableSectionDto;
    use cablepath_desktop_ui::department_ui::{SectionList, WorkingFor};
    use cablepath_desktop_ui::project_ui::ProjectCtl;
    let owner = Owner::new();
    owner.with(|| {
        let ws = Workspace::new();
        ws.departments.set(vec![
            d("audio", "Sound", "#ff5c5c"),
            d("video", "Video", "#4da3ff"),
        ]);
        ws.sections.set(vec![
            CableSectionDto {
                department: "audio".into(),
                name: "Main stage".into(),
            },
            CableSectionDto {
                department: "video".into(),
                name: "Projection".into(),
            },
        ]);
        ws.active_department.set(Some("audio".into()));
        ws.active_section.set(Some("Main stage".into()));
        let bar = view! { <WorkingFor ws=ws /> }.to_html();
        assert!(bar.contains("Sound \u{203a} Main stage"), "{bar}");
        assert!(bar.contains("data-testid=\"working-for-change\""));
        let list = view! { <SectionList ws=ws ctl=ProjectCtl::inert(true, false) department="audio".to_string() /> }
            .to_html();
        assert!(list.contains("Main stage"));
        assert!(!list.contains("Projection"));
    });
}
