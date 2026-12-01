//! Validation panel (spec §12): the core's issues for the open project,
//! errors first, each with its object, suggested correction and a button
//! that takes the operator where it is fixed. Counts only; no lengths.

use crate::icons;
use cablepath_app_dto::{SeverityDto, ValidationIssueDto};
use leptos::prelude::*;

/// (errors, warnings, info) in a list of issues.
pub fn counts(issues: &[ValidationIssueDto]) -> (usize, usize, usize) {
    issues
        .iter()
        .fold((0, 0, 0), |(e, w, i), x| match x.severity {
            SeverityDto::Error => (e + 1, w, i),
            SeverityDto::Warning => (e, w + 1, i),
            SeverityDto::Info => (e, w, i + 1),
        })
}

/// Text of the top bar chip (short: the bar is tight) and its tone (`bad`,
/// `warn` or `ok`). Info alone counts as OK.
pub fn status_text(issues: &[ValidationIssueDto]) -> (String, &'static str) {
    match counts(issues) {
        (0, 0, _) => ("Validation OK".into(), "ok"),
        (0, w, _) => (format!("Validation \u{b7} {w} avert."), "warn"),
        (e, 0, _) => (format!("Validation \u{b7} {e} err."), "bad"),
        (e, w, _) => (
            format!("Validation \u{b7} {e} err. \u{b7} {w} avert."),
            "bad",
        ),
    }
}

/// Label of the panel's button for a fix (`None`: no button).
pub fn fix_label(fix: &str) -> Option<&'static str> {
    Some(match fix {
        "open_drawing" => "Aller au plan",
        "open_route" => "Ouvrir sur le plan",
        "trace_line" => "Tracer",
        "open_takeoff" => "Ouvrir dans Takeoff",
        "open_settings" => "Ouvrir R\u{e9}glages",
        _ => return None,
    })
}

fn object_label(i: &ValidationIssueDto) -> String {
    let kind = match i.object_kind.as_str() {
        "drawing" => "Plan",
        "route" => "C\u{e2}ble",
        "sheet_line" => "Ligne de feuille",
        "rule" => "R\u{e8}gle",
        _ => "Projet",
    };
    match &i.object_id {
        Some(id) => format!("{kind} {id}"),
        None => kind.to_string(),
    }
}

/// Which severities the panel shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SeverityFilter {
    #[default]
    All,
    Errors,
    Warnings,
    Info,
}

impl SeverityFilter {
    pub fn matches(self, s: SeverityDto) -> bool {
        matches!(
            (self, s),
            (SeverityFilter::All, _)
                | (SeverityFilter::Errors, SeverityDto::Error)
                | (SeverityFilter::Warnings, SeverityDto::Warning)
                | (SeverityFilter::Info, SeverityDto::Info)
        )
    }
}

/// The Validation page. `issues`: from the last saved state (`None`: no
/// project open). `on_fix`: runs the issue's fix (go to the route, trace the
/// line, open a section).
#[component]
pub fn ValidationSection(
    issues: Option<Signal<Vec<ValidationIssueDto>>>,
    on_fix: Callback<ValidationIssueDto>,
) -> impl IntoView {
    let Some(issues) = issues else {
        return view! {
            <div class="page" data-testid="section-validation">
                <div class="page-head"><h2>"Validation"</h2></div>
                <p class="muted">"Ouvrez un projet : la validation lit ses donn\u{e9}es enregistr\u{e9}es (plan, parcours, feuille de tirage, fichiers)."</p>
            </div>
        }
        .into_any();
    };
    let filter = RwSignal::new(SeverityFilter::All);
    let summary = move || {
        let (e, w, i) = issues.with(|v| counts(v));
        format!("{e} erreur(s) \u{b7} {w} avertissement(s) \u{b7} {i} info(s)")
    };
    let filter_button = move |f: SeverityFilter, text: &'static str| {
        view! {
            <button type="button" aria-pressed=move || (filter.get() == f).to_string()
                on:click=move |_| filter.set(f)>{text}</button>
        }
    };
    let rows = move || {
        let f = filter.get();
        let list: Vec<ValidationIssueDto> = issues.with(|v| {
            v.iter()
                .filter(|i| f.matches(i.severity))
                .cloned()
                .collect()
        });
        if list.is_empty() {
            let text = if issues.with(Vec::is_empty) {
                "Aucun probl\u{e8}me trouv\u{e9} dans le projet enregistr\u{e9}."
            } else {
                "Aucun probl\u{e8}me de cette gravit\u{e9}."
            };
            return view! { <p class="chip ok" data-testid="validation-clean">{text}</p> }
                .into_any();
        }
        list.into_iter()
            .map(|i| {
                let (class, icon, sev) = match i.severity {
                    SeverityDto::Error => ("v-issue error", icons::x_circle().into_any(), "Erreur"),
                    SeverityDto::Warning => ("v-issue warning", icons::alert_triangle().into_any(), "Avertissement"),
                    SeverityDto::Info => ("v-issue info", icons::minus_circle().into_any(), "Info"),
                };
                let button = fix_label(&i.fix).map(|label| {
                    let it = i.clone();
                    view! {
                        <button type="button" class="btn" data-testid="validation-fix" data-fix=i.fix.clone()
                            on:click=move |_| on_fix.run(it.clone())>{label}</button>
                    }
                });
                view! {
                    <li class=class data-testid="validation-issue" data-code=i.code.clone() data-object=i.object_id.clone().unwrap_or_default()>
                        <span class="v-sev" title=sev aria-label=sev>{icon}</span>
                        <div class="v-body">
                            <div class="v-line">
                                <span class="v-object mono">{object_label(&i)}</span>
                                <span class="v-code mono muted">{i.code.clone()}</span>
                            </div>
                            <p class="v-message">{i.message.clone()}</p>
                            <p class="v-action muted"><strong>"Correction : "</strong>{i.action.clone()}</p>
                        </div>
                        {button}
                    </li>
                }
                .into_any()
            })
            .collect_view()
            .into_any()
    };
    view! {
        <div class="page" data-testid="section-validation">
            <div class="page-head">
                <h2>"Validation"</h2>
                <span class="muted" data-testid="validation-summary">{summary}</span>
            </div>
            <p class="muted small">"Calcul\u{e9}e \u{e0} chaque enregistrement \u{e0} partir des donn\u{e9}es du projet : plan, parcours, r\u{e9}sultats du moteur, feuille de tirage et fichiers d'origine."</p>
            <div class="tk-tools">
                <div class="seg-control" role="group" aria-label="Gravit\u{e9}" data-testid="validation-filter">
                    {filter_button(SeverityFilter::All, "Tous")}
                    {filter_button(SeverityFilter::Errors, "Erreurs")}
                    {filter_button(SeverityFilter::Warnings, "Avertissements")}
                    {filter_button(SeverityFilter::Info, "Infos")}
                </div>
            </div>
            <ul class="v-list" data-testid="validation-list">{rows}</ul>
        </div>
    }
    .into_any()
}
