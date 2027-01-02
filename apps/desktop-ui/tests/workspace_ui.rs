//! Saved-project screens: notes, slack, export, unrestored cables, joined
//! cables, pull sheet and the feet-inches / percent parsers. Native SSR.
#![recursion_limit = "512"]
use cablepath_app_dto::{
    CalculationResultDto, ColumnMappingDto, ContributionDto, ContributionSourceDto,
    ExportResultDto, FindingDto, PullSheetPreviewDto, RuleKindDto, SeverityDto, SheetIssueDto,
    SheetRawLineDto, SheetReadDto, SlackPolicyDto, StockSelectionDto, UnrestoredRouteDto,
};
use cablepath_desktop_ui::api;
use cablepath_desktop_ui::components::{
    DeleteRoute, EditRoute, ExportBody, NotesField, ProjectCtl, PullSheetReview, RouteDetails,
    RouteEntry, SharedRunsBar, SlackCard, TakeoffTable, WorkspaceNotices, build_slack_input,
    export_counts, format_size, slack_pending, untraced_state,
};
use cablepath_desktop_ui::format::{
    UnitMode, format_percent_bp, parse_feet_inches, parse_percent_bp,
};
use cablepath_desktop_ui::inspector::InspectorTab;
use leptos::prelude::*;

fn resolved() -> CalculationResultDto {
    serde_json::from_str(include_str!("../fixtures/resolved.json")).unwrap()
}

fn entry(r: CalculationResultDto) -> RouteEntry {
    RouteEntry {
        route_id: r.route_id.clone(),
        label: r.route_id.clone(),
        from: None,
        to: None,
        cable_type: None,
        connector: None,
        notes: String::new(),
        traced: true,
        sheet_length: None,
        drawing: None,
        result: r,
    }
}

fn details(e: RouteEntry, ctl: Option<ProjectCtl>) -> String {
    view! { <RouteDetails entry=e units=UnitMode::FeetInches margin_um=None
    tab=RwSignal::new(InspectorTab::Formula) project=ctl /> }
    .to_html()
}

fn policy(family: Option<&str>, approved: bool) -> SlackPolicyDto {
    SlackPolicyDto {
        family: family.map(str::to_string),
        id: "SLACK-1".into(),
        percent_bp: 1050,
        min_um: 914_400,
        max_um: 3_048_000,
        approved_by: approved.then(|| "A. Reviewer".to_string()),
        approved_date: approved.then(|| "2026-11-20".to_string()),
        revision: 3,
    }
}

// ---- parse_feet_inches (hand-calculated, 1 ft = 304 800 um, 1 in = 25 400 um) ----

#[test]
fn feet_inches_accepts_the_documented_forms() {
    assert_eq!(parse_feet_inches("3'"), Ok(914_400));
    assert_eq!(parse_feet_inches("3' 6\""), Ok(1_066_800));
    assert_eq!(parse_feet_inches("3'6\""), Ok(1_066_800));
    assert_eq!(parse_feet_inches("3.5'"), Ok(1_066_800));
    assert_eq!(parse_feet_inches("3,5'"), Ok(1_066_800));
    assert_eq!(parse_feet_inches("42\""), Ok(1_066_800));
    assert_eq!(parse_feet_inches("  42\"  "), Ok(1_066_800));
    assert_eq!(parse_feet_inches("0"), Ok(0));
    assert_eq!(parse_feet_inches("0'"), Ok(0));
    // Curly quotes from a word processor.
    assert_eq!(parse_feet_inches("3\u{2019} 6\u{201d}"), Ok(1_066_800));
    // The app's own output form (84' 11 11/16").
    // 84 ft = 25 603 200; 11 11/16 in = 296 862,5 -> 25 900 062,5 rounded up.
    assert_eq!(parse_feet_inches("84' 11 11/16\""), Ok(25_900_063));
}

#[test]
fn feet_inches_fractions_are_exact_and_a_half_micrometre_rounds_up() {
    assert_eq!(parse_feet_inches("1/2\""), Ok(12_700));
    assert_eq!(parse_feet_inches("1/8\""), Ok(3_175));
    assert_eq!(parse_feet_inches("6 1/2\""), Ok(165_100));
    assert_eq!(parse_feet_inches("3' 6 1/2\""), Ok(1_079_500));
    assert_eq!(parse_feet_inches("42.5\""), Ok(1_079_500));
    // 1/16 in = 1 587.5 um: rounded up to the next whole micrometre.
    assert_eq!(parse_feet_inches("1/16\""), Ok(1_588));
    assert_eq!(parse_feet_inches("1/4\""), Ok(6_350));
}

#[test]
fn feet_inches_refuses_anything_ambiguous_in_french() {
    for bad in [
        "",
        "  ",
        "42",
        "3.5' 6\"",
        "3' 12\"",
        "3' 20\"",
        "-3'",
        "3'' 6\"x",
        "abc",
        "3' 6",
        "3 6\"",
        "1/0\"",
        "1/2/3\"",
        "3'6'",
        "1 5/4\"",
        "3 ' 6 \" 2 \"",
        "99999999999'",
    ] {
        let e = parse_feet_inches(bad).expect_err(bad);
        assert!(!e.is_empty(), "{bad}");
        assert!(
            e.contains("Format")
                || e.contains("Unit\u{e9}")
                || e.contains("ambigu")
                || e.contains("vide")
                || e.contains("n\u{e9}gative")
                || e.contains("trop grande"),
            "{bad}: {e}"
        );
    }
    assert!(
        parse_feet_inches("42")
            .unwrap_err()
            .starts_with("Unit\u{e9} manquante")
    );
    assert!(
        parse_feet_inches("3.5' 6\"")
            .unwrap_err()
            .contains("ambigu")
    );
}

#[test]
fn length_fields_accept_metric_and_named_units_too() {
    // Spec 7A section 7: an imperial project still takes metric input.
    assert_eq!(parse_feet_inches("1.5 m"), Ok(1_500_000));
    assert_eq!(parse_feet_inches("1,5 m"), Ok(1_500_000));
    assert_eq!(parse_feet_inches("5000 mm"), Ok(5_000_000));
    assert_eq!(parse_feet_inches("25 ft"), Ok(7_620_000));
    assert_eq!(parse_feet_inches("10 in"), Ok(254_000));
    assert_eq!(parse_feet_inches("80 ft 8 3/8 in"), Ok(24_596_725));
    let mixed = parse_feet_inches("1 m 6\"").unwrap_err();
    assert!(mixed.contains("mélangées"), "{mixed}");
    assert!(mixed.starts_with('U'), "{mixed}");
}

#[test]
fn percent_parses_to_basis_points_with_a_french_comma() {
    assert_eq!(parse_percent_bp("10"), Ok(1000));
    assert_eq!(parse_percent_bp("10,5"), Ok(1050));
    assert_eq!(parse_percent_bp("10.5 %"), Ok(1050));
    assert_eq!(parse_percent_bp("0,01"), Ok(1));
    assert_eq!(parse_percent_bp("100"), Ok(10_000));
    for bad in ["", "abc", "-5", "100,01", "10,555", "101"] {
        assert!(parse_percent_bp(bad).is_err(), "{bad}");
    }
    assert_eq!(format_percent_bp(1050), "10,5 %");
    assert_eq!(format_percent_bp(1000), "10 %");
    assert_eq!(format_percent_bp(1005), "10,05 %");
}

#[test]
fn slack_input_is_built_from_the_typed_fields() {
    let i = build_slack_input("", "10,5", "3'", "10'", "A. Reviewer", "2026-11-20").unwrap();
    assert_eq!(i.family, None);
    assert_eq!(
        (i.percent_bp, i.min_um, i.max_um),
        (1050, 914_400, 3_048_000)
    );
    assert_eq!(i.approved_by.as_deref(), Some("A. Reviewer"));
    let pending = build_slack_input("HDMI", "5", "1'", "2'", "", "").unwrap();
    assert_eq!(pending.family.as_deref(), Some("HDMI"));
    assert_eq!((pending.approved_by, pending.approved_date), (None, None));
    // Errors name the field.
    assert!(
        build_slack_input("", "x", "3'", "4'", "", "")
            .unwrap_err()
            .starts_with("Pourcentage")
    );
    assert!(
        build_slack_input("", "5", "3", "4'", "", "")
            .unwrap_err()
            .starts_with("Minimum")
    );
    assert!(
        build_slack_input("", "5", "3'", "4", "", "")
            .unwrap_err()
            .starts_with("Maximum")
    );
    assert!(
        build_slack_input("", "5", "5'", "4'", "", "")
            .unwrap_err()
            .contains("d\u{e9}passe")
    );
    assert!(
        build_slack_input("", "5", "3'", "4'", "Bob", "")
            .unwrap_err()
            .contains("incompl")
    );
    assert!(
        build_slack_input("", "5", "3'", "4'", "Bob", "20/11/2026")
            .unwrap_err()
            .contains("AAAA-MM-JJ")
    );
}

// ---- Screens ----

#[test]
fn takeoff_notes_cell_shows_the_route_note_and_the_sheet_length_is_evidence() {
    let mut a = entry(resolved());
    a.notes = "Passer par le plafond".into();
    a.sheet_length = Some("100 ft".into());
    let html = view! {
        <TakeoffTable entries=vec![a] units=Signal::stored(UnitMode::Metres)
            on_select=Callback::new(|_| {}) />
    }
    .to_html();
    assert!(html.contains("data-col=\"notes\""));
    assert!(html.contains("Passer par le plafond"));
    assert!(html.contains("Longueur feuille") && html.contains("100 ft"));
    assert!(!html.contains("\u{e0} venir"));
}

#[test]
fn takeoff_untraced_line_shows_a_state_and_never_a_length() {
    let mut r = resolved();
    r.resolved = false;
    r.measured_path_um = None;
    r.required_length_um = None;
    r.stock = StockSelectionDto::Unresolved;
    r.findings = vec![FindingDto {
        severity: SeverityDto::Error,
        code: "ROUTE_NOT_TRACED".into(),
        subject: r.route_id.clone(),
        message: "pas de parcours".into(),
    }];
    let mut e = entry(r);
    e.traced = false;
    assert_eq!(untraced_state(&e), Some("non trac\u{e9}"));
    let html = view! {
        <TakeoffTable entries=vec![e.clone()] units=Signal::stored(UnitMode::Metres)
            on_select=Callback::new(|_| {}) />
    }
    .to_html();
    assert!(html.contains("non trac\u{e9}"));
    assert!(!html.contains("NON R\u{c9}SOLU"));
    // Details: the only action is to trace it.
    let ctl = ProjectCtl::inert(true, true);
    let d = details(e.clone(), Some(ctl));
    assert!(d.contains("data-testid=\"trace-planned\""), "{d}");
    // A route that could not be restored has no trace action.
    e.result.findings[0].code = "ROUTE_NOT_RESTORED".into();
    assert_eq!(untraced_state(&e), Some("non restaur\u{e9}"));
    assert!(!details(e.clone(), Some(ctl)).contains("data-testid=\"trace-planned\""));
    // Neither can be edited: they have no route on the plan.
    assert!(!details(e, Some(ctl)).contains("data-testid=\"edit-route\""));
}

#[test]
fn a_traced_route_can_be_edited_and_the_banner_offers_a_way_out() {
    let ctl = ProjectCtl::inert(true, true);
    let d = details(entry(resolved()), Some(ctl));
    assert!(
        d.contains("data-testid=\"edit-route\"") && d.contains("Modifier le trac\u{e9}"),
        "{d}"
    );
    // Without a project there is nothing to save the edit to.
    let html =
        view! { <EditRoute route_id="C-001".to_string() ctl=ProjectCtl::inert(false, false) /> }
            .to_html();
    assert!(!html.contains("edit-route"));
    ctl.editing.set(Some("C-007".into()));
    let html = view! { <WorkspaceNotices ctl=ctl /> }.to_html();
    assert!(html.contains("data-testid=\"edit-route-banner\""));
    assert!(html.contains("Modification du trac\u{e9} de C-007"));
    assert!(html.contains("Annuler la modification"));
}

#[test]
fn notes_field_is_editable_with_a_project_and_disabled_without() {
    let on = view! { <NotesField route_id="R-1".to_string() notes="Prise sol".to_string()
    ctl=ProjectCtl::inert(true, false) /> }
    .to_html();
    assert!(on.contains("value=\"Prise sol\""), "{on}");
    assert!(!on.contains("disabled"));
    let off = view! { <NotesField route_id="R-1".to_string() notes=String::new()
    ctl=ProjectCtl::inert(false, false) /> }
    .to_html();
    assert!(off.contains("disabled") && off.contains("Ouvrez un projet"));
}

#[test]
fn delete_route_asks_inline_and_never_uses_a_browser_dialog() {
    let html =
        view! { <DeleteRoute route_id="R-1".to_string() ctl=ProjectCtl::inert(true, false) /> }
            .to_html();
    assert!(
        html.contains("data-testid=\"delete-route\"") && html.contains("Supprimer le c\u{e2}ble")
    );
    assert!(!html.contains("delete-confirm"));
    let none =
        view! { <DeleteRoute route_id="R-1".to_string() ctl=ProjectCtl::inert(false, false) /> }
            .to_html();
    assert!(!none.contains("delete-route"));
}

#[test]
fn slack_card_lists_policies_with_pending_and_approved_states() {
    let ctl = ProjectCtl::inert(true, false);
    ctl.slack
        .set(vec![policy(None, false), policy(Some("HDMI 4K"), true)]);
    let html = view! { <SlackCard ctl=ctl families=Signal::stored(vec!["HDMI 4K".to_string()])
    units=Signal::stored(UnitMode::FeetInches) /> }
    .to_html();
    assert!(html.contains("D\u{e9}faut") && html.contains("HDMI 4K"));
    assert!(html.contains("10,5 %"));
    assert!(html.contains("3' 0\"") && html.contains("10' 0\""));
    assert!(html.contains("en attente d'approbation"));
    assert!(html.matches("data-testid=\"slack-pending\"").count() == 1);
    assert!(html.contains("A. Reviewer") && html.contains("2026-11-20"));
    assert!(html.contains("R\u{e9}vision des r\u{e8}gles : 3"));
    assert!(html.contains("data-testid=\"slack-form\""));
    assert!(slack_pending(&policy(None, false)) && !slack_pending(&policy(None, true)));
}

#[test]
fn slack_card_without_a_project_explains_and_has_no_form() {
    let html =
        view! { <SlackCard ctl=ProjectCtl::inert(false, false) families=Signal::stored(Vec::new())
        units=Signal::stored(UnitMode::FeetInches) /> }
        .to_html();
    assert!(html.contains("Ouvrez un projet"));
    assert!(!html.contains("data-testid=\"slack-form\""));
    assert!(html.contains("slack-empty"));
}

#[test]
fn export_card_is_disabled_with_a_reason_and_enabled_with_a_drawing() {
    let off = view! { <ExportBody ctl=ProjectCtl::inert(false, false) /> }.to_html();
    assert_eq!(off.matches("disabled").count(), 6, "{off}");
    assert!(off.contains("Ouvrez un projet"));
    let no_drawing = view! { <ExportBody ctl=ProjectCtl::inert(true, false) /> }.to_html();
    assert!(no_drawing.contains("Importez un dessin"));
    let on = view! { <ExportBody ctl=ProjectCtl::inert(true, true) /> }.to_html();
    assert_eq!(on.matches("disabled").count(), 0);
    for id in [
        "export-csv",
        "export-xlsx",
        "export-pdf",
        "export-json",
        "export-svg",
        "export-png",
    ] {
        assert!(on.contains(id), "{id}");
    }
    assert!(!on.contains("export-why"));
}

#[test]
fn export_result_shows_path_size_counts_and_the_unresolved_warning() {
    let ctl = ProjectCtl::inert(true, true);
    let r = ExportResultDto {
        path: "C:\\Projets\\Salle.cablepath\\exports\\takeoff.xlsx".into(),
        size_bytes: 12_345,
        route_count: 5,
        unresolved_count: 2,
    };
    assert_eq!(export_counts(&r), "5 c\u{e2}bles, 2 non r\u{e9}solus");
    assert_eq!(format_size(12_345), "12\u{2009}345 octets");
    ctl.export_result.set(Some(Ok(r)));
    let html = view! { <ExportBody ctl=ctl /> }.to_html();
    assert!(html.contains("takeoff.xlsx") && html.contains("5 c\u{e2}bles, 2 non r\u{e9}solus"));
    assert!(html.contains("export-unresolved-warning") && html.contains("longueurs vides"));
    let clean = ProjectCtl::inert(true, true);
    clean.export_result.set(Some(Ok(ExportResultDto {
        path: "x.csv".into(),
        size_bytes: 1,
        route_count: 1,
        unresolved_count: 0,
    })));
    let html = view! { <ExportBody ctl=clean /> }.to_html();
    assert!(html.contains("1 c\u{e2}ble, 0 non r\u{e9}solu"));
    assert!(!html.contains("export-unresolved-warning"));
    let failed = ProjectCtl::inert(true, true);
    failed.export_result.set(Some(Err("disque plein".into())));
    assert!(
        view! { <ExportBody ctl=failed /> }
            .to_html()
            .contains("disque plein")
    );
}

#[test]
fn unrestored_cables_and_opening_warnings_are_always_listed() {
    let ctl = ProjectCtl::inert(true, true);
    ctl.drawing_name.set(Some("salle.dxf".into()));
    ctl.notices.set(vec!["l'original a chang\u{e9}".into()]);
    ctl.unrestored.set(vec![UnrestoredRouteDto {
        route_id: "R-009".into(),
        picks: vec!["a".into(), "b".into()],
        cable_type: None,
        reason: "point introuvable sur le plan".into(),
        drawing_source_id: None,
        unmeasured: false,
    }]);
    let html = view! { <WorkspaceNotices ctl=ctl /> }.to_html();
    assert!(html.contains("salle.dxf"));
    assert!(html.contains("l'original a chang\u{e9}"));
    assert!(html.contains("data-testid=\"unrestored\""));
    assert!(html.contains("R-009") && html.contains("point introuvable sur le plan"));
    assert!(html.contains("Retirer le c\u{e2}ble R-009") && html.contains(">Retirer<"));
    // Tracing a sheet line shows its banner with a way out.
    ctl.planned.set(Some("C-12".into()));
    let html = view! { <WorkspaceNotices ctl=ctl /> }.to_html();
    assert!(
        html.contains("Trac\u{e9} du c\u{e2}ble C-12") && html.contains("Annuler le trac\u{e9}")
    );
}

#[test]
fn joined_cables_show_an_amber_warning_and_the_real_slack_contribution() {
    let mut r = resolved();
    r.stock = StockSelectionDto::Joined {
        lengths_um: vec![30_480_000, 15_240_000],
        catalog_revision: "INV-1".into(),
    };
    r.findings.push(FindingDto {
        severity: SeverityDto::Warning,
        code: "STOCK_JOINED".into(),
        subject: r.route_id.clone(),
        message: "2 c\u{e2}bles joints (1 raccord)".into(),
    });
    r.contributions.push(ContributionDto {
        label: "Mou 10,5 %".into(),
        source: ContributionSourceDto::Rule {
            rule_id: "SLACK-1".into(),
            kind: RuleKindDto::Slack,
            revision: 3,
        },
        length_um: 1_000_000,
    });
    let html = details(entry(r), None);
    assert!(html.contains("data-testid=\"rd-joined-warning\""));
    assert!(html.contains("STOCK_JOINED") && html.contains("2 c\u{e2}bles joints (1 raccord)"));
    assert!(html.contains("Mou 10,5 %"));
    assert!(html.contains("2 tourets joints"));
    assert!(html.contains(", 1 raccord)"));
    assert!(html.contains("C\u{e2}bles joints : 1 raccord"));
    assert!(!html.contains("mou en %"));
    assert!(!html.contains("enregistrement des notes"));
}

#[test]
fn a_line_without_a_cable_type_says_to_choose_one() {
    let mut r = resolved();
    r.resolved = false;
    r.findings.push(FindingDto {
        severity: SeverityDto::Error,
        code: "STOCK_CATALOG_MISSING".into(),
        subject: r.route_id.clone(),
        message: "pas de catalogue".into(),
    });
    let html = details(entry(r), None);
    assert!(html.contains("Choisissez le type de c\u{e2}ble"));
    assert!(!details(entry(resolved()), None).contains("Choisissez le type"));
}

#[test]
fn pull_sheet_review_shows_mapping_issues_and_the_kept_cables() {
    let p = PullSheetPreviewDto {
        revision: "PS-ab12".into(),
        encoding: "UTF-8".into(),
        delimiter: ";".into(),
        headers: vec![
            "ID".into(),
            "Source".into(),
            "Dest".into(),
            "Type".into(),
            "Longueur".into(),
        ],
        mapping: ColumnMappingDto {
            cable_id: 0,
            from: 1,
            to: 2,
            cable_type: Some(3),
            length: Some(4),
            notes: None,
            ..Default::default()
        },
        auto_mapped: true,
        row_count: 12,
        issues: vec![SheetIssueDto {
            row: 4,
            message: "identifiant en double".into(),
        }],
        added: vec!["C-1".into()],
        removed: vec!["C-9".into()],
        changed: vec!["C-2".into()],
        traced_not_in_sheet: vec!["R-7".into()],
        unchanged: false,
        traced_changed: vec![],
        ..Default::default()
    };
    let html = view! { <PullSheetReview preview=p busy=Signal::stored(false)
    on_apply=Callback::new(|_| {}) on_cancel=Callback::new(|_| {}) /> }
    .to_html();
    for needle in [
        "PS-ab12",
        "UTF-8",
        "s\u{e9}parateur ;",
        "12 ligne(s)",
        "colonne 5",
        "Longueur",
        "non mapp\u{e9}",
        "ligne 4",
        "identifiant en double",
        "C-1",
        "C-9",
        "C-2",
        "R-7",
        "conserv\u{e9}s",
    ] {
        assert!(html.contains(needle), "{needle}");
    }
    assert!(
        html.contains("data-testid=\"sheet-apply\"")
            && html.contains("data-testid=\"sheet-cancel\"")
    );
}

#[test]
fn ipc_arguments_use_the_command_parameter_names() {
    assert_eq!(
        api::ws_import_args("a.dxf", true),
        serde_json::json!({"path": "a.dxf", "copy": true})
    );
    assert_eq!(
        api::ws_drawing_args("SRC-1"),
        serde_json::json!({"sourceId": "SRC-1"})
    );
    assert_eq!(
        api::ws_remove_route_args("R"),
        serde_json::json!({"routeId": "R"})
    );
    assert_eq!(
        api::ws_notes_args("R", "n"),
        serde_json::json!({"routeId": "R", "notes": "n"})
    );
    assert_eq!(
        api::ws_remove_slack_args(None),
        serde_json::json!({"family": null})
    );
    assert_eq!(
        api::ws_export_args("pdf"),
        serde_json::json!({"format": "pdf"})
    );
    assert_eq!(
        api::ws_trace_planned_args("C-1", &["a".to_string()]),
        serde_json::json!({"cableId": "C-1", "picks": ["a"]})
    );
    assert_eq!(
        api::ws_edit_route_args("C-002", &["a".to_string(), "p:1,2".to_string()]),
        serde_json::json!({"routeId": "C-002", "picks": ["a", "p:1,2"]})
    );
    assert_eq!(
        api::ws_create_run_args("C-001", 2, "FOH"),
        serde_json::json!({"routeId": "C-001", "upto": 2, "name": "FOH"})
    );
    assert_eq!(
        api::ws_edit_run_args("PC-01", &["a".to_string(), "b".to_string()]),
        serde_json::json!({"runId": "PC-01", "picks": ["a", "b"]})
    );
    assert_eq!(
        api::ws_remove_run_args("PC-01"),
        serde_json::json!({"runId": "PC-01"})
    );
    assert_eq!(
        api::ws_rename_run_args("PC-01", "N"),
        serde_json::json!({"runId": "PC-01", "name": "N"})
    );
    assert_eq!(
        api::ws_preview_pullsheet_args("s.csv", &SheetReadDto::default()),
        serde_json::json!({"path": "s.csv", "mapping": null, "sheet": null, "headerLine": null, "ignoreSaved": false})
    );
    let read = SheetReadDto {
        sheet: Some("Résumé".into()),
        header_line: Some(3),
        mapping: Some(ColumnMappingDto {
            cable_id: 0,
            from: 1,
            to: 2,
            ..Default::default()
        }),
        ignore_saved: true,
    };
    assert_eq!(
        api::ws_sheet_edit_args("PJ-01", "quantity", Some("1")),
        serde_json::json!({"cableId": "PJ-01", "field": "quantity", "value": "1"})
    );
    assert_eq!(
        api::ws_sheet_edit_args("PJ-01", "quantity", None),
        serde_json::json!({"cableId": "PJ-01", "field": "quantity"})
    );
    let v = api::ws_preview_pullsheet_args("s.xlsx", &read);
    assert_eq!(v["ignoreSaved"], true);
    assert_eq!(v["sheet"], "Résumé");
    assert_eq!(v["headerLine"], 3);
    assert_eq!(v["mapping"]["to"], 2);
    assert!(v["mapping"]["notes"].is_null());
    let input = build_slack_input("", "10", "3'", "10'", "", "").unwrap();
    let v = api::ws_slack_args(&input);
    assert_eq!(v["input"]["percent_bp"], 1000);
    assert!(v["input"]["family"].is_null());
}

#[test]
fn shared_runs_list_their_length_once_and_a_route_can_share_its_start() {
    let ctl = ProjectCtl::inert(true, true);
    // No run: no bar.
    assert!(
        !view! { <SharedRunsBar ctl=ctl /> }
            .to_html()
            .contains("shared-runs")
    );
    ctl.runs.set(vec![cablepath_app_dto::SharedRunDto {
        run_id: "PC-01".into(),
        name: "FOH \u{2192} sc\u{e8}ne".into(),
        picks: vec!["a".into(), "b".into()],
        points: vec![[0.0, 0.0], [1.0, 0.0]],
        measured_um: Some(6_096_000),
        used_by: vec!["C-001".into(), "C-002".into()],
    }]);
    let html = view! { <SharedRunsBar ctl=ctl /> }.to_html();
    assert!(
        html.contains("data-testid=\"shared-run\"") && html.contains("FOH \u{2192} sc\u{e8}ne")
    );
    assert!(
        html.contains("20&#x27; 0\"") || html.contains("20' 0\""),
        "{html}"
    );
    assert!(html.contains("2 c\u{e2}ble(s) : C-001, C-002"));
    assert!(
        html.contains("data-testid=\"run-edit\"") && html.contains("data-testid=\"run-remove\"")
    );
    // A traced route without a run offers to share its start; one on a run
    // shows the run instead.
    ctl.traced.set(vec![cablepath_app_dto::TracedPathDto {
        route_id: "C-003".into(),
        points: vec![],
        picks: vec!["a".into(), "b".into(), "c".into()],
    }]);
    let mut r = resolved();
    r.route_id = "C-003".into();
    let d = details(entry(r), Some(ctl));
    assert!(d.contains("data-testid=\"share-run\""), "{d}");
    let mut r = resolved();
    r.route_id = "C-001".into();
    let d = details(entry(r), Some(ctl));
    assert!(d.contains("data-testid=\"rd-shared-run\"") && d.contains("PC-01"));
    assert!(!d.contains("data-testid=\"share-run\""));
    // Editing a run shows its banner.
    ctl.editing_run.set(Some("PC-01".into()));
    let html = view! { <WorkspaceNotices ctl=ctl /> }.to_html();
    assert!(html.contains("data-testid=\"edit-run-banner\""));
}

#[test]
fn link_commands_name_the_line_and_the_route() {
    let a = cablepath_desktop_ui::api::ws_link_args("SPK-L", "C-001");
    assert_eq!(
        a,
        serde_json::json!({ "cableId": "SPK-L", "routeId": "C-001" })
    );
}

#[test]
fn a_workbook_review_names_its_worksheet_and_offers_the_others() {
    let p = PullSheetPreviewDto {
        revision: "PS-cd34".into(),
        encoding: "Excel (.xlsx)".into(),
        headers: vec!["Item #".into(), "D\u{e9}part".into(), "Arriv\u{e9}e".into()],
        mapping: ColumnMappingDto {
            cable_id: 0,
            from: 1,
            to: 2,
            ..Default::default()
        },
        auto_mapped: true,
        row_count: 5,
        sheet: Some("Tirage".into()),
        sheets: vec!["Tirage".into(), "Notes".into(), "R\u{e9}sum\u{e9}".into()],
        ..Default::default()
    };
    let html = view! { <PullSheetReview preview=p busy=Signal::stored(false)
    on_apply=Callback::new(|_| {}) on_cancel=Callback::new(|_| {})
    on_read=Callback::new(|_: SheetReadDto| {}) /> }
    .to_html();
    assert!(html.contains("Excel (.xlsx)"), "{html}");
    assert!(html.contains("feuille \u{ab} Tirage \u{bb}"), "{html}");
    assert!(!html.contains("s\u{e9}parateur"), "{html}");
    let at = html.find("data-testid=\"sheet-worksheet\"").unwrap();
    let select = &html[at..at + html[at..].find("</select>").unwrap()];
    assert_eq!(select.matches("<option").count(), 3);
    // A CSV or a one-sheet workbook offers no choice.
    let csv = PullSheetPreviewDto {
        encoding: "UTF-8".into(),
        delimiter: ";".into(),
        ..Default::default()
    };
    let html = view! { <PullSheetReview preview=csv busy=Signal::stored(false)
    on_apply=Callback::new(|_| {}) on_cancel=Callback::new(|_| {}) /> }
    .to_html();
    assert!(!html.contains("sheet-worksheet") && html.contains("s\u{e9}parateur ;"));
}

#[test]
fn a_sheet_without_known_columns_offers_the_header_line_and_a_select_per_field() {
    let line = |n: u32, cells: &[&str]| SheetRawLineDto {
        line: n,
        cells: cells.iter().map(|c| c.to_string()).collect(),
    };
    let p = PullSheetPreviewDto {
        revision: "PS-ef56".into(),
        encoding: "UTF-8".into(),
        delimiter: ";".into(),
        headers: vec!["Ref".into(), "Start".into(), "End".into()],
        auto_mapped: true,
        header_line: 2,
        head: vec![
            line(1, &["Gala 2026", "", ""]),
            line(2, &["Ref", "Start", "End"]),
            line(3, &["X-1", "RACK-01", "PJ-01"]),
        ],
        missing: vec!["origine (De, From, Source, D\u{e9}part)".into()],
        ..Default::default()
    };
    let html = view! { <PullSheetReview preview=p busy=Signal::stored(false)
    on_apply=Callback::new(|_| {}) on_cancel=Callback::new(|_| {})
    on_read=Callback::new(|_: SheetReadDto| {}) /> }
    .to_html();
    // The header line is chosen from the first lines; the title is skipped.
    let at = html.find("data-testid=\"sheet-header-line\"").unwrap();
    let select = &html[at..at + html[at..].find("</select>").unwrap()];
    assert_eq!(select.matches("<option").count(), 3, "{select}");
    assert!(select.contains("ligne 1 \u{b7} Gala 2026"), "{select}");
    assert!(
        html.contains("1 ligne(s) au-dessus ignor\u{e9}e(s)"),
        "{html}"
    );
    // What is missing, one select per field (header names offered), and
    // nothing to apply until the columns are chosen.
    assert!(html.contains("data-testid=\"sheet-missing\""), "{html}");
    assert!(html.contains("colonnes \u{e0} choisir"), "{html}");
    assert_eq!(html.matches("data-testid=\"sheet-col\"").count(), 11);
    assert!(html.contains("colonne 2 (B) \u{b7} Start"), "{html}");
    let apply = html.find("data-testid=\"sheet-apply\"").unwrap();
    assert!(html[apply..apply + 80].contains("disabled"), "{html}");
    assert!(html.contains("Choisissez les colonnes requises"), "{html}");
}

#[test]
fn an_ambiguous_automatic_match_is_confirmed_before_applying() {
    let p = PullSheetPreviewDto {
        encoding: "UTF-8".into(),
        delimiter: ",".into(),
        headers: vec![
            "C\u{e2}ble".into(),
            "Item #".into(),
            "De".into(),
            "\u{c0}".into(),
        ],
        mapping: ColumnMappingDto {
            cable_id: 1,
            from: 2,
            to: 3,
            ..Default::default()
        },
        auto_mapped: true,
        header_line: 1,
        head: vec![SheetRawLineDto {
            line: 2,
            cells: vec!["C-1".into(), "X-1".into(), "RACK-01".into(), "PJ-01".into()],
        }],
        row_count: 1,
        ambiguous: vec!["n\u{b0} de c\u{e2}ble : \u{ab} Item # \u{bb} (colonne B) retenue".into()],
        ..Default::default()
    };
    let html = view! { <PullSheetReview preview=p busy=Signal::stored(false)
    on_apply=Callback::new(|_| {}) on_cancel=Callback::new(|_| {})
    on_read=Callback::new(|_: SheetReadDto| {}) /> }
    .to_html();
    assert!(html.contains("data-testid=\"sheet-ambiguous\""), "{html}");
    assert!(html.contains("Confirmer ces colonnes"), "{html}");
    // The sample value under the chosen cable id column.
    assert!(html.contains(">X-1<"), "{html}");
    let apply = html.find("data-testid=\"sheet-apply\"").unwrap();
    assert!(html[apply..apply + 80].contains("disabled"), "{html}");
}

#[test]
fn a_reused_reading_is_named_and_can_be_detected_again() {
    let p = PullSheetPreviewDto {
        encoding: "UTF-8".into(),
        delimiter: ";".into(),
        headers: vec!["Ref".into(), "Start".into(), "End".into()],
        mapping: ColumnMappingDto {
            cable_id: 0,
            from: 1,
            to: 2,
            ..Default::default()
        },
        header_line: 2,
        row_count: 2,
        reused: true,
        edits_affected: vec!["PJ-01 \u{b7} quantit\u{e9} : modifi\u{e9} \u{e0} la main".into()],
        reading_note: Some(
            "lecture de la feuille appliqu\u{e9}e reprise : en-t\u{ea}te ligne 2".into(),
        ),
        ..Default::default()
    };
    let html = view! { <PullSheetReview preview=p busy=Signal::stored(false)
    on_apply=Callback::new(|_| {}) on_cancel=Callback::new(|_| {})
    on_read=Callback::new(|_: SheetReadDto| {}) /> }
    .to_html();
    assert!(html.contains("data-testid=\"sheet-reading\""), "{html}");
    assert!(html.contains("reprise : en-t\u{ea}te ligne 2"), "{html}");
    assert!(html.contains("data-testid=\"sheet-redetect\""), "{html}");
    assert!(
        html.contains("colonnes de la feuille appliqu\u{e9}e"),
        "{html}"
    );
    // Nothing to confirm: Apply is available.
    let apply = html.find("data-testid=\"sheet-apply\"").unwrap();
    assert!(!html[apply..apply + 60].contains("disabled"), "{html}");
    // Not reused: the note is a warning, with no "detect again".
    let p = PullSheetPreviewDto {
        headers: vec!["C\u{e2}ble".into(), "De".into(), "\u{c0}".into()],
        auto_mapped: true,
        header_line: 1,
        reading_note: Some("lecture de la feuille appliqu\u{e9}e non reprise".into()),
        ..Default::default()
    };
    let html = view! { <PullSheetReview preview=p busy=Signal::stored(false)
    on_apply=Callback::new(|_| {}) on_cancel=Callback::new(|_| {}) /> }
    .to_html();
    assert!(
        html.contains("non reprise") && !html.contains("sheet-redetect"),
        "{html}"
    );
}

#[test]
fn an_edited_sheet_value_shows_beside_the_sheet_value_with_revert() {
    use cablepath_app_dto::{SheetEditDto, SheetLineDto};
    use cablepath_desktop_ui::details::SheetValues;
    let line = SheetLineDto {
        cable_id: "PJ-01".into(),
        sheet_row: 3,
        description: "Projecteur".into(),
        quantity: "4".into(),
        from: "RACK-01".into(),
        to: "PJ-01".into(),
        edits: vec![SheetEditDto {
            field: "quantity".into(),
            value: "1".into(),
            original: "2".into(),
        }],
        ..Default::default()
    };
    let ctl = ProjectCtl::inert(true, true);
    let html = view! { <SheetValues line=line.clone() several=false ctl=Some(ctl) /> }.to_html();
    assert!(
        html.contains("ligne 3 (valeurs d'origine \u{b7} 1 modification(s))"),
        "{html}"
    );
    let at = html.find("data-testid=\"rd-sheet-edited\"").unwrap();
    let dd = &html[at..at + html[at..].find("</dd>").unwrap()];
    // The edit, marked, beside the sheet's value now and when edited.
    assert!(dd.contains(">1<") && dd.contains("modifi\u{e9}"), "{dd}");
    assert!(dd.contains("feuille : 4"), "{dd}");
    assert!(
        dd.contains("\u{ab} 2 \u{bb} lors de la modification"),
        "{dd}"
    );
    assert!(dd.contains("data-testid=\"rd-sheet-revert\""), "{dd}");
    // Unedited values are the sheet's; the form offers every field.
    assert!(html.contains("<dd>Projecteur</dd>"), "{html}");
    let at = html.find("data-testid=\"rd-sheet-field\"").unwrap();
    let select = &html[at..at + html[at..].find("</select>").unwrap()];
    assert_eq!(select.matches("<option").count(), 9);
    // Read-only (no project): no form, no revert.
    let html = view! { <SheetValues line=line several=true ctl=None /> }.to_html();
    assert!(
        !html.contains("data-testid=\"rd-sheet-edit\"") && !html.contains("rd-sheet-revert"),
        "{html}"
    );
    assert!(html.contains("PJ-01 \u{b7} ligne 3"), "{html}");
}

#[test]
fn a_pdf_review_names_its_format_without_a_delimiter() {
    let p = PullSheetPreviewDto {
        revision: "PS-pdf1".into(),
        encoding: "PDF (texte)".into(),
        row_count: 5,
        auto_mapped: true,
        ..Default::default()
    };
    let html = view! { <PullSheetReview preview=p busy=Signal::stored(false)
    on_apply=Callback::new(|_| {}) on_cancel=Callback::new(|_| {}) /> }
    .to_html();
    assert!(html.contains("PDF (texte)"), "{html}");
    assert!(html.contains("5 ligne(s)"), "{html}");
    assert!(
        !html.contains("s\u{e9}parateur") && !html.contains("encodage"),
        "{html}"
    );
    assert!(!html.contains("sheet-worksheet"), "{html}");
}
