//! Command palette (spec §11): catalogue, availability with reasons,
//! ranking, cables, recent commands and the rendered overlay. SSR.
#![recursion_limit = "512"]
use cablepath_desktop_ui::palette::{
    CableHit, CommandId, CommandPalette, PaletteContext, PaletteItem, availability, catalog,
    push_recent, results, score,
};
use leptos::prelude::*;

fn ctx(project: bool, drawing: bool, sel: Option<&str>) -> PaletteContext {
    PaletteContext {
        project_open: project,
        drawing_open: drawing,
        selected_route: sel.map(str::to_string),
        ticked: 0,
        can_import: project,
        can_undo: false,
    }
}

fn cables() -> Vec<CableHit> {
    vec![
        CableHit {
            route_id: "C-001".into(),
            from: Some("RACK-01".into()),
            to: Some("SPK-L".into()),
            cable_type: Some("XLR3".into()),
            traced: true,
        },
        CableHit {
            route_id: "MON-09".into(),
            from: Some("RACK-02".into()),
            to: None,
            cable_type: None,
            traced: false,
        },
    ]
}

fn ids(v: &[PaletteItem]) -> Vec<String> {
    v.iter()
        .map(|i| match i {
            PaletteItem::Command { id, .. } => id.as_str().to_string(),
            PaletteItem::Cable(h) => format!("#{}", h.route_id),
        })
        .collect()
}

#[test]
fn the_catalogue_has_every_spec_command_with_stable_ids() {
    for id in [
        CommandId::NewRoute,
        CommandId::Measure,
        CommandId::AssignCable,
        CommandId::DuplicateRoute,
        CommandId::SplitRoute,
        CommandId::MergeRoutes,
        CommandId::FindCable,
        CommandId::OpenTakeoff,
        CommandId::ImportDrawing,
        CommandId::ImportPullSheet,
        CommandId::ExportSchedule,
        CommandId::ValidateProject,
        CommandId::SaveProject,
    ] {
        assert!(catalog().iter().any(|c| c.id == id), "{id:?}");
        assert_eq!(CommandId::parse(id.as_str()), Some(id));
    }
    assert!(
        catalog()
            .iter()
            .all(|c| !c.label.is_empty() && !c.description.is_empty())
    );
    let mut seen = std::collections::HashSet::new();
    assert!(catalog().iter().all(|c| seen.insert(c.id.as_str())));
}

#[test]
fn unavailable_commands_say_why_instead_of_pretending() {
    let none = ctx(false, false, None);
    let open = ctx(true, true, None);
    // Not built yet: always unavailable, with the reason.
    for id in [
        CommandId::Measure,
        CommandId::DuplicateRoute,
        CommandId::SplitRoute,
        CommandId::MergeRoutes,
    ] {
        assert!(
            availability(id, &open)
                .unwrap_err()
                .contains("Pas encore disponible")
        );
    }
    // Need a project / a drawing / a selection.
    assert!(
        availability(CommandId::NewRoute, &none)
            .unwrap_err()
            .contains("projet")
    );
    assert!(
        availability(CommandId::NewRoute, &ctx(true, false, None))
            .unwrap_err()
            .contains("dessin")
    );
    assert!(availability(CommandId::NewRoute, &open).is_ok());
    assert!(availability(CommandId::FrameRoute, &open).is_err());
    assert!(availability(CommandId::FrameRoute, &ctx(true, true, Some("C-001"))).is_ok());
    assert!(availability(CommandId::AssignCable, &open).is_err());
    assert!(
        availability(
            CommandId::AssignCable,
            &PaletteContext {
                ticked: 2,
                ..open.clone()
            }
        )
        .is_ok()
    );
    // Saving is automatic: explained, never a fake action.
    assert!(
        availability(CommandId::SaveProject, &open)
            .unwrap_err()
            .contains("d\u{e9}j\u{e0} enregistr\u{e9}e")
    );
    // Navigation always works.
    assert!(availability(CommandId::OpenTakeoff, &none).is_ok());
}

#[test]
fn search_ranks_commands_and_cables() {
    assert!(score("valid", "Valider le projet").is_some());
    assert!(
        score("etalon", "\u{c9}talonner le dessin").is_some(),
        "accents folded"
    );
    assert!(score("xyz", "Valider le projet").is_none());
    let c = ctx(true, true, None);
    // French and English words both find the command.
    assert_eq!(
        ids(&results("valider", &c, &[], &[]))[0],
        "validate_project"
    );
    assert_eq!(ids(&results("export", &c, &[], &[]))[0], "export_schedule");
    assert!(ids(&results("split", &c, &[], &[])).contains(&"split_route".to_string()));
    // A cable id comes first; cables match on equipment and type too.
    assert_eq!(ids(&results("c-001", &c, &cables(), &[]))[0], "#C-001");
    assert!(ids(&results("spk-l", &c, &cables(), &[])).contains(&"#C-001".to_string()));
    assert_eq!(ids(&results("mon", &c, &cables(), &[]))[0], "#MON-09");
    assert!(results("zzzz", &c, &cables(), &[]).is_empty());
}

#[test]
fn empty_query_lists_recent_then_context_then_the_rest() {
    let c = ctx(true, true, Some("C-001"));
    let recent = push_recent(
        &push_recent(&[], CommandId::OpenTakeoff),
        CommandId::ValidateProject,
    );
    assert_eq!(
        recent,
        vec![CommandId::ValidateProject, CommandId::OpenTakeoff]
    );
    let v = results("", &c, &cables(), &recent);
    let ids = ids(&v);
    assert_eq!(
        &ids[..4],
        &[
            "validate_project",
            "open_takeoff",
            "frame_route",
            "assign_cable"
        ]
    );
    assert_eq!(ids.len(), catalog().len(), "each command once, no cables");
    // Unavailable ones last.
    let first_off = v.iter().position(|i| !i.runnable()).unwrap();
    assert!(v[first_off..].iter().all(|i| !i.runnable()));
    // The recent list keeps 5, most recent first, no duplicates.
    let mut r = Vec::new();
    for id in [
        CommandId::OpenPlans,
        CommandId::OpenTakeoff,
        CommandId::OpenReports,
        CommandId::OpenSettings,
        CommandId::OpenLibrary,
        CommandId::OpenPlans,
    ] {
        r = push_recent(&r, id);
    }
    assert_eq!(r.len(), 5);
    assert_eq!(r[0], CommandId::OpenPlans);
    assert_eq!(r.iter().filter(|x| **x == CommandId::OpenPlans).count(), 1);
}

#[test]
fn the_overlay_renders_items_shortcuts_and_reasons() {
    let open = RwSignal::new(true);
    let html = view! {
        <CommandPalette open=open ctx=Signal::stored(ctx(true, true, None)) cables=Signal::stored(cables())
            recent=RwSignal::new(vec![CommandId::OpenTakeoff]) on_run=Callback::new(|_| {}) />
    }
    .to_html();
    assert!(html.contains("role=\"dialog\"") && html.contains("data-testid=\"palette-input\""));
    assert!(html.contains("role=\"listbox\"") && html.contains("role=\"option\""));
    assert_eq!(
        html.matches("data-testid=\"palette-item\"").count(),
        catalog().len()
    );
    assert!(html.contains("data-command=\"new_route\""));
    assert!(html.contains("r\u{e9}cent"), "recent tag");
    assert!(
        html.contains("<kbd class=\"pal-key\">L</kbd>"),
        "shortcut shown"
    );
    assert!(html.contains("Pas encore disponible"), "reason shown");
    assert!(html.contains("aria-disabled=\"true\""));
    assert!(html.contains("Raccourcis clavier") && html.contains("Ctrl+K"));
    // Closed: hidden.
    let html = view! {
        <CommandPalette open=RwSignal::new(false) ctx=Signal::stored(ctx(false, false, None)) cables=Signal::stored(Vec::new())
            recent=RwSignal::new(Vec::new()) on_run=Callback::new(|_| {}) />
    }
    .to_html();
    assert!(html.contains("hidden"));
    // A query with no match says so.
    let q = RwSignal::new("zzzz".to_string());
    let html = view! {
        <CommandPalette open=open ctx=Signal::stored(ctx(true, true, None)) cables=Signal::stored(cables())
            recent=RwSignal::new(Vec::new()) on_run=Callback::new(|_| {}) query=q />
    }
    .to_html();
    assert!(html.contains("data-testid=\"palette-empty\""), "{html}");
}
