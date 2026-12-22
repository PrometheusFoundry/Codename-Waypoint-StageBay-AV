//! Validation panel (spec §12): the core's issues for the open project,
//! errors first, each with its object, suggested correction and a button
//! that takes the operator where it is fixed. Counts only; no lengths.

use crate::i18n::tr;
use crate::icons;
use cablepath_app_dto::{SeverityDto, ValidationHistoryDto, ValidationIssueDto};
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

/// Warnings a reviewer accepted.
pub fn accepted_count(issues: &[ValidationIssueDto]) -> usize {
    issues.iter().filter(|i| i.accepted()).count()
}

/// (errors, open warnings, info): accepted warnings left out.
pub fn open_counts(issues: &[ValidationIssueDto]) -> (usize, usize, usize) {
    let (e, w, i) = counts(issues);
    (e, w - accepted_count(issues), i)
}

/// `3 avertissement(s)`, or `3 avertissement(s) dont 1 accepté(s)`.
pub fn warnings_text(issues: &[ValidationIssueDto]) -> String {
    let w = counts(issues).1;
    match accepted_count(issues) {
        0 => format!("{w} {}", tr("avertissement(s)")),
        a => format!(
            "{w} {} {a} {}",
            tr("avertissement(s) dont"),
            tr("accept\u{e9}(s)")
        ),
    }
}

/// Text of the top bar chip (short: the bar is tight) and its tone (`bad`,
/// `warn` or `ok`). Info alone counts as OK; so do accepted warnings.
pub fn status_text(issues: &[ValidationIssueDto]) -> (String, &'static str) {
    match open_counts(issues) {
        (0, 0, _) => (tr("Validation OK").into(), "ok"),
        (0, w, _) => (
            format!("{} \u{b7} {w} {}", tr("Validation"), tr("avert.")),
            "warn",
        ),
        (e, 0, _) => (
            format!("{} \u{b7} {e} {}", tr("Validation"), tr("err.")),
            "bad",
        ),
        (e, w, _) => (
            format!(
                "{} \u{b7} {e} {} \u{b7} {w} {}",
                tr("Validation"),
                tr("err."),
                tr("avert.")
            ),
            "bad",
        ),
    }
}

/// Label of the panel's button for a fix (`None`: no button).
pub fn fix_label(fix: &str) -> Option<&'static str> {
    Some(match fix {
        "open_drawing" => tr("Aller au plan"),
        "open_route" => tr("Ouvrir sur le plan"),
        "trace_line" => tr("Tracer"),
        "open_takeoff" => tr("Ouvrir dans Takeoff"),
        "open_settings" => tr("Ouvrir R\u{e9}glages"),
        _ => return None,
    })
}

fn object_label(i: &ValidationIssueDto) -> String {
    let kind = match i.object_kind.as_str() {
        "drawing" => tr("Plan"),
        "route" => tr("C\u{e2}ble"),
        "sheet_line" => tr("Ligne de feuille"),
        "rule" => tr("R\u{e8}gle"),
        _ => tr("Projet"),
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

/// Accepting warnings from the panel (implementation plan §7). The reviewer
/// name is kept between acceptances; reason is asked each time.
#[derive(Clone, Copy)]
pub struct ValidationReview {
    /// (issue id, reviewer, reason).
    pub on_accept: Callback<(String, String, String)>,
    /// (issue id, reviewer).
    pub on_withdraw: Callback<(String, String)>,
    pub reviewer: RwSignal<String>,
    /// The last refusal from the core (shown above the list).
    pub error: RwSignal<Option<String>>,
    pub history: Signal<Vec<ValidationHistoryDto>>,
    /// The issue whose form is open (closed after a saved change).
    pub open: RwSignal<Option<String>>,
}

impl ValidationReview {
    /// Handles that do nothing (tests and the build without a backend).
    pub fn inert() -> Self {
        ValidationReview {
            on_accept: Callback::new(|_: (String, String, String)| {}),
            on_withdraw: Callback::new(|_: (String, String)| {}),
            reviewer: RwSignal::new(String::new()),
            error: RwSignal::new(None),
            history: Signal::stored(Vec::new()),
            open: RwSignal::new(None),
        }
    }
}

/// The accept / withdraw form of one warning card.
fn review_form(review: ValidationReview, issue: &ValidationIssueDto) -> AnyView {
    let open = review.open;
    let id = issue.id.clone();
    let is_open = {
        let id = StoredValue::new(id.clone());
        move || open.with(|o| id.with_value(|id| o.as_deref() == Some(id.as_str())))
    };
    let accepted = issue.disposition.clone();
    let reason = RwSignal::new(String::new());
    let toggle = {
        let id = id.clone();
        move |_| {
            review.error.set(None);
            reason.set(String::new());
            open.update(|o| {
                *o = if o.as_deref() == Some(id.as_str()) {
                    None
                } else {
                    Some(id.clone())
                }
            });
        }
    };
    let status = accepted.as_ref().map(|d| {
        view! {
            <p class="v-accepted small" data-testid="validation-accepted">
                {icons::check_circle()}
                {format!(" {} {} {} {} : {}", tr("Accept\u{e9} par"), d.reviewer, tr("le"), d.accepted_at.replace('T', " ").trim_end_matches('Z'), d.reason)}
            </p>
        }
    });
    let label = if accepted.is_some() {
        tr("Retirer l'acceptation")
    } else {
        tr("Accepter\u{2026}")
    };
    let toggle_id = if accepted.is_some() {
        "validation-withdraw"
    } else {
        "validation-accept"
    };
    let withdraw = accepted.is_some();
    let form = move || {
        is_open().then(|| {
            let id = id.clone();
            let id2 = id.clone();
            let reviewer = review.reviewer;
            let reviewer_field = view! {
                <label class="v-field">{tr("R\u{e9}viseur")}
                    <input type="text" data-testid="validation-reviewer" placeholder=tr("Nom")
                        prop:value=move || reviewer.get()
                        on:input=move |ev| reviewer.set(event_target_value(&ev)) />
                </label>
            };
            if withdraw {
                return view! {
                    <div class="v-form" data-testid="validation-form">
                        {reviewer_field}
                        <button type="button" class="btn" data-testid="validation-withdraw-confirm"
                            disabled=move || reviewer.with(|r| r.trim().is_empty())
                            on:click=move |_| review.on_withdraw.run((id.clone(), reviewer.get_untracked()))>
                            {tr("Retirer : l'avertissement redevient ouvert")}</button>
                    </div>
                }.into_any();
            }
            view! {
                <div class="v-form" data-testid="validation-form">
                    {reviewer_field}
                    <label class="v-field grow">{tr("Raison")}
                        <input type="text" data-testid="validation-reason" placeholder=tr("Pourquoi cet avertissement est acceptable")
                            prop:value=move || reason.get()
                            on:input=move |ev| reason.set(event_target_value(&ev)) />
                    </label>
                    <button type="button" class="btn primary" data-testid="validation-accept-confirm"
                        disabled=move || reviewer.with(|r| r.trim().is_empty()) || reason.with(|r| r.trim().is_empty())
                        on:click=move |_| review.on_accept.run((id2.clone(), reviewer.get_untracked(), reason.get_untracked()))>
                        {tr("Accepter l'avertissement")}</button>
                </div>
            }.into_any()
        })
    };
    view! {
        <div class="v-review">
            {status}
            <button type="button" class="btn ghost small" data-testid=toggle_id
                aria-expanded=move || is_open().to_string() on:click=toggle>{label}</button>
            {form}
        </div>
    }
    .into_any()
}

/// Acceptance history (append-only), newest first.
fn history_view(review: ValidationReview) -> impl IntoView {
    move || {
        let rows = review.history.get();
        (!rows.is_empty()).then(|| {
            let n = rows.len();
            let items = rows
                .into_iter()
                .rev()
                .map(|h| {
                    let what = if h.action == "accepted" { tr("Accept\u{e9}") } else { tr("Retir\u{e9}") };
                    view! {
                        <li data-testid="validation-history-row" data-action=h.action.clone()>
                            <span class="mono small">{h.recorded_at.replace('T', " ").trim_end_matches('Z').to_string()}</span>
                            " "<strong>{what}</strong>{tr(" par ")}{h.reviewer.clone()}" \u{b7} "
                            <span class="mono">{h.issue_id.clone()}</span>
                            <span class="muted">{format!(" \u{2014} {} ({})", crate::i18n_msg::tr_msg(&h.message), h.reason)}</span>
                        </li>
                    }
                })
                .collect_view();
            view! {
                <details class="v-history" data-testid="validation-history">
                    <summary>{format!("{} ({n})", tr("Historique des acceptations"))}</summary>
                    <ul>{items}</ul>
                </details>
            }
        })
    }
}

/// The Validation page. `issues`: from the last saved state (`None`: no
/// project open). `on_fix`: runs the issue's fix (go to the route, trace the
/// line, open a section). `review`: accept warnings (none: read-only).
#[component]
pub fn ValidationSection(
    issues: Option<Signal<Vec<ValidationIssueDto>>>,
    on_fix: Callback<ValidationIssueDto>,
    #[prop(optional)] review: Option<ValidationReview>,
) -> impl IntoView {
    let Some(issues) = issues else {
        return view! {
            <div class="page" data-testid="section-validation">
                <div class="page-head"><h2>{tr("Validation")}</h2></div>
                <crate::components::NeedProject text=tr("Ouvrez un projet : la validation lit ses donn\u{e9}es enregistr\u{e9}es (plan, parcours, feuille de tirage, fichiers).") testid="validation-no-project" />
            </div>
        }
        .into_any();
    };
    let filter = RwSignal::new(SeverityFilter::All);
    let summary = move || {
        let (e, _, i) = issues.with(|v| counts(v));
        let w = issues.with(|v| warnings_text(v));
        format!(
            "{e} {} \u{b7} {w} \u{b7} {i} {}",
            tr("erreur(s)"),
            tr("info(s)")
        )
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
                tr("Aucun probl\u{e8}me trouv\u{e9} dans le projet enregistr\u{e9}.")
            } else {
                tr("Aucun probl\u{e8}me de cette gravit\u{e9}.")
            };
            return view! { <p class="chip ok" data-testid="validation-clean">{text}</p> }
                .into_any();
        }
        list.into_iter()
            .map(|i| {
                let (class, icon, sev) = match i.severity {
                    SeverityDto::Error => ("v-issue error", icons::x_circle().into_any(), tr("Erreur")),
                    SeverityDto::Warning if i.accepted() => ("v-issue accepted", icons::check_circle().into_any(), tr("Avertissement accept\u{e9}")),
                    SeverityDto::Warning => ("v-issue warning", icons::alert_triangle().into_any(), tr("Avertissement")),
                    SeverityDto::Info => ("v-issue info", icons::minus_circle().into_any(), tr("Info")),
                };
                let reviewing = review
                    .filter(|_| i.severity == SeverityDto::Warning)
                    .map(|r| review_form(r, &i));
                let button = fix_label(&i.fix).map(|label| {
                    let it = i.clone();
                    view! {
                        <button type="button" class="btn" data-testid="validation-fix" data-fix=i.fix.clone()
                            on:click=move |_| on_fix.run(it.clone())>{label}</button>
                    }
                });
                view! {
                    <li class=class data-testid="validation-issue" data-code=i.code.clone() data-object=i.object_id.clone().unwrap_or_default()
                        data-accepted=i.accepted().to_string()>
                        <span class="v-sev" title=sev aria-label=sev>{icon}</span>
                        <div class="v-body">
                            <div class="v-line">
                                <span class="v-object mono">{object_label(&i)}</span>
                                <span class="v-code mono muted">{i.code.clone()}</span>
                            </div>
                            <p class="v-message">{crate::i18n_msg::tr_msg(&i.message)}</p>
                            <p class="v-action muted"><strong>{tr("Correction : ")}</strong>{crate::i18n_msg::tr_msg(&i.action)}</p>
                            {reviewing}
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
                <h2>{tr("Validation")}</h2>
                <span class="muted" data-testid="validation-summary">{summary}</span>
            </div>
            <p class="muted small">{tr("Calcul\u{e9}e \u{e0} chaque enregistrement \u{e0} partir des donn\u{e9}es du projet : plan, parcours, r\u{e9}sultats du moteur, feuille de tirage et fichiers d'origine. Un avertissement peut \u{ea}tre accept\u{e9} par un r\u{e9}viseur, avec une raison ; une erreur se corrige.")}</p>
            <div class="tk-tools">
                <div class="seg-control" role="group" aria-label=tr("Gravit\u{e9}") data-testid="validation-filter">
                    {filter_button(SeverityFilter::All, tr("Tous"))}
                    {filter_button(SeverityFilter::Errors, tr("Erreurs"))}
                    {filter_button(SeverityFilter::Warnings, tr("Avertissements"))}
                    {filter_button(SeverityFilter::Info, tr("Infos"))}
                </div>
            </div>
            {move || review.and_then(|r| r.error.get()).map(|e| view! { <p class="blockers" role="alert" data-testid="validation-error">{e}</p> })}
            <ul class="v-list" data-testid="validation-list">{rows}</ul>
            {review.map(history_view)}
        </div>
    }
    .into_any()
}
