//! Production workspace (SSR, synthetic data): no master yet, the Master
//! dashboard, a department, the change inbox, reports, and the rights note.
use cablepath_app_dto::showfile::*;
use cablepath_desktop_ui::production_ui::*;
use leptos::prelude::*;

fn dept(id: &str, fr: &str, en: &str, modules: &[&str]) -> DepartmentDto {
    DepartmentDto {
        id: id.into(),
        key: id.trim_start_matches("dept-").into(),
        name_fr: fr.into(),
        name_en: en.into(),
        status: "active".into(),
        modules: modules.iter().map(|m| m.to_string()).collect(),
        ..Default::default()
    }
}

fn state() -> ShowFileStateDto {
    ShowFileStateDto {
        has_master: true,
        info: Some(ShowInfoDto {
            name: "Gala synthétique".into(),
            project_number: "P-1".into(),
            client: "Client".into(),
            venue: "Salle".into(),
            status: "prep".into(),
            revision: 1,
        }),
        departments: vec![
            dept("dept-video", "Vidéo", "Video", &["led_wall"]),
            dept("dept-audio", "Audio", "Audio", &["equipment"]),
        ],
        records: vec![
            ShowRecordDto {
                id: "wall-1".into(),
                kind: "led_wall".into(),
                owner_dept: Some("dept-video".into()),
                revision: 2,
                ..Default::default()
            },
            ShowRecordDto {
                id: "plan-1".into(),
                kind: "drawing_plan".into(),
                owner_dept: None,
                revision: 1,
                ..Default::default()
            },
        ],
        summary: MasterSummaryDto {
            live_records: 2,
            by_department: vec![
                CountDto {
                    key: Some("dept-video".into()),
                    count: 1,
                },
                CountDto {
                    key: None,
                    count: 1,
                },
            ],
            ..Default::default()
        },
        ..Default::default()
    }
}

fn inbox() -> ChangeInboxDto {
    ChangeInboxDto {
        open_total: 1,
        by_department: vec![CountDto {
            key: Some("dept-audio".into()),
            count: 1,
        }],
        changes: vec![ChangeDto {
            id: 7,
            record_id: "wall-1".into(),
            revision: 2,
            kind: "led_wall".into(),
            owner_dept: Some("dept-video".into()),
            changed_fields: vec!["rows".into()],
            changed_by: "vera".into(),
            notices: vec![
                ChangeNoticeDto {
                    id: 41,
                    dept_id: "dept-audio".into(),
                    via: "rule:rule-1".into(),
                    status: "open".into(),
                    ..Default::default()
                },
                ChangeNoticeDto {
                    id: 42,
                    dept_id: "dept-video".into(),
                    status: "acknowledged".into(),
                    ack_by: Some("vera".into()),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn render(st: ShowFileStateDto, ib: ChangeInboxDto, tab: Option<Tab>, err: Option<&str>) -> String {
    let st = RwSignal::new(st);
    let ib = RwSignal::new(ib);
    let error = RwSignal::new(err.map(String::from));
    let message = RwSignal::new(None::<String>);
    view! {
        <ProductionView state=st.into() inbox=ib.into() person=RwSignal::new(String::new())
            error=error message=message initial=tab.unwrap_or(Tab::Master)
            on_refresh=Callback::new(|_| {}) on_create=Callback::new(|_| {}) on_seed=Callback::new(|_| {})
            on_ack=Callback::new(|_| {}) on_report=Callback::new(|_| {}) />
    }
    .to_html()
}

#[test]
fn without_a_master_it_offers_to_create_one_and_always_states_the_rights_limit() {
    let h = render(
        ShowFileStateDto::default(),
        ChangeInboxDto::default(),
        None,
        None,
    );
    assert!(h.contains("prod-create-btn"), "{h}");
    assert!(!h.contains("prod-master"));
    assert!(h.contains("prod-honesty"));
}

#[test]
fn the_master_dashboard_counts_records_and_open_notices_per_department() {
    let h = render(state(), inbox(), None, None);
    assert!(h.contains("Gala synthétique"), "{h}");
    assert!(h.contains("prod-dept-dept-video") && h.contains("prod-dept-dept-audio"));
    assert!(h.contains("prod-dept-master"));
    assert!(h.contains("prod-totals"));
    assert!(!h.contains("prod-no-depts"));
}

#[test]
fn a_show_without_departments_offers_the_standard_ones() {
    let mut s = state();
    s.departments.clear();
    let h = render(s, ChangeInboxDto::default(), None, None);
    assert!(h.contains("prod-seed"), "{h}");
}

#[test]
fn the_change_inbox_offers_acknowledge_only_on_open_notices() {
    let h = render(state(), inbox(), Some(Tab::Changes), None);
    assert!(h.contains("prod-change-7"), "{h}");
    assert!(h.contains("prod-ack-41") && h.contains("prod-noimpact-41"));
    assert!(!h.contains("prod-ack-42"), "a closed notice has no buttons");
    assert!(h.contains("vera"));
    let empty = render(state(), ChangeInboxDto::default(), Some(Tab::Changes), None);
    assert!(empty.contains("prod-no-changes"));
}

#[test]
fn reports_are_offered_for_the_master_and_each_department_in_three_formats() {
    let h = render(state(), inbox(), Some(Tab::Reports), None);
    for f in ["csv", "xlsx", "pdf"] {
        assert!(h.contains(&format!("prod-report-master-{f}")), "{f}");
        assert!(h.contains(&format!("prod-report-dept-audio-{f}")), "{f}");
    }
}

#[test]
fn a_backend_refusal_is_shown_as_an_alert() {
    let h = render(
        state(),
        inbox(),
        None,
        Some("vera ne peut pas modifier ceci"),
    );
    assert!(
        h.contains("prod-error") && h.contains("vera ne peut pas modifier ceci"),
        "{h}"
    );
}

#[test]
fn helpers_label_statuses_and_find_counts() {
    let s = state();
    assert_eq!(live_of(&s, &None), 1);
    assert_eq!(live_of(&s, &Some("dept-audio".into())), 0);
    assert_eq!(open_of(&inbox(), "dept-audio"), 1);
    assert_eq!(open_of(&inbox(), "dept-video"), 0);
    assert!(is_plan_record("layer") && !is_plan_record("led_wall"));
    assert_eq!(dept_label(&s, &Some("dept-nope".into())), "dept-nope");
    assert_eq!(status_label("no_impact"), "Aucun impact");
}

#[test]
fn the_departments_page_lists_each_department_and_asks_to_choose_one() {
    let h = render(state(), inbox(), Some(Tab::Departments), None);
    assert!(
        h.contains("prod-pick-dept-video") && h.contains("prod-pick-dept-audio"),
        "{h}"
    );
    assert!(h.contains("prod-pick-hint"));
}

#[test]
fn record_kinds_have_words_and_an_unknown_kind_is_shown_as_it_is() {
    assert_eq!(kind_name("rf_coordination"), "Coordination RF");
    assert_eq!(kind_name("kind_of_tomorrow"), "kind_of_tomorrow");
    // Every module of the department templates (crates/showfile).
    for t in [
        "camera",
        "circuit",
        "consumption",
        "dmx_universe",
        "electrical_requirement",
        "equipment",
        "fixture",
        "ground_support",
        "io_list",
        "led_wall",
        "lighting_plot",
        "mic_assignment",
        "patch",
        "playback",
        "power_distribution",
        "power_requirement",
        "projector",
        "rf_coordination",
        "rigging",
        "signal_flow",
        "stage_config",
        "task",
        "truss",
        "video_routing",
        "weight_load",
    ] {
        assert_ne!(kind_name(t), t, "no word for {t}");
    }
}
