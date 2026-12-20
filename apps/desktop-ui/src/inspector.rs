//! Right-hand inspector: formula, rules and audit, the route strip.

use crate::components::*;
use crate::findings::{severity_label, severity_name, sort_findings};
use crate::format::{UnitMode, format_length, format_metres, rule_kind_label};
use crate::i18n::tr;
use cablepath_app_dto::{CalculationResultDto, ContributionSourceDto, FindingDto, SeverityDto};
use leptos::prelude::*;

fn value(id: &'static str, um: Option<i64>, units: UnitMode) -> impl IntoView {
    match um {
        None => {
            view! { <strong data-testid=id class="unresolved">{unresolved()}</strong> }.into_any()
        }
        Some(v) => view! { <strong data-testid=id class="mono">{format_length(v, units)}</strong> }
            .into_any(),
    }
}

/// The formula tab: every term the core summed, in core order, then the
/// core's totals and stock choice. It never adds lengths together.
#[component]
pub fn Breakdown(
    result: CalculationResultDto,
    #[prop(optional)] units: UnitMode,
    /// Spare length from the core summary (stock minus required), if any.
    #[prop(optional)]
    margin_um: Option<i64>,
) -> impl IntoView {
    let blocking: Vec<FindingDto> = sort_findings(&result.findings)
        .into_iter()
        .filter(|f| f.severity == SeverityDto::Error)
        .collect();
    let not_resolved = !shows_resolved(&result);
    let rows = result
        .contributions
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let (kind_class, src) = match &c.source {
                ContributionSourceDto::Segment { segment_id, source } => {
                    ("term seg", format!("{segment_id} \u{b7} {source}"))
                }
                ContributionSourceDto::Rule {
                    rule_id,
                    kind,
                    revision,
                } => (
                    "term rule",
                    format!("{rule_id} \u{b7} {} r{revision}", rule_kind_label(*kind)),
                ),
            };
            let sign = if i == 0 { "" } else { "+ " };
            view! {
                <li class=kind_class>
                    <span class="term-label">{format!("{sign}{}", c.label)}</span>
                    <span class="muted mono src">{src}</span>
                    <span class="mono len">{format_length(c.length_um, units)}</span>
                </li>
            }
        })
        .collect_view();
    let unresolved_rows = result
        .unresolved_segments
        .iter()
        .map(|u| {
            view! {
                <li class="term unresolved-row" data-testid="unresolved-segment">
                    <span class="term-label">{format!("{} {}", tr("segment"), u.segment_id)}<br /><span class="muted">{u.reason.clone()}</span></span>
                    <span class="muted mono src">{format!("{} \u{b7} {}", u.segment_id, u.source)}</span>
                    <strong class="unresolved">{unresolved()}</strong>
                </li>
            }
        })
        .collect_view();
    let stock = match result.stock.catalog_revision() {
        Some(catalog_revision) => {
            let shown = result
                .stock
                .pieces_um()
                .iter()
                .map(|p| format_length(*p, units))
                .collect::<Vec<_>>()
                .join(" + ");
            view! {
                <strong data-testid="selected-stock" class="mono">
                    {shown}" "<span class="muted">"("{catalog_revision.to_string()}")"</span>
                </strong>
            }
            .into_any()
        }
        None => {
            view! { <strong data-testid="selected-stock" class="unresolved">{unresolved()}</strong> }
                .into_any()
        }
    };
    let joined = result.stock.pieces_um().len() > 1;
    let margin = (!not_resolved).then_some(margin_um).flatten().map(|m| {
        view! {
            <p class="margin">
                <span class="mono" data-testid="stock-margin">{format!("+{}", format_length(m, units.compact()))}</span>{if joined { tr(" de marge (somme des tourets moins longueur requise)") } else { tr(" de marge (touret moins longueur requise)") }}
            </p>
        }
    });
    let blockers = not_resolved.then(|| {
        let body = if blocking.is_empty() {
            view! { <p>{tr("Le r\u{e9}sultat n'est pas r\u{e9}solu, mais le moteur n'a signal\u{e9} aucune erreur. N'utilisez pas ces valeurs.")}</p> }
                .into_any()
        } else {
            let items = blocking
                .iter()
                .map(|f| {
                    view! { <li><code>{f.code.clone()}</code>" "{f.subject.clone()}": "{f.message.clone()}</li> }
                })
                .collect_view();
            view! { <ul>{items}</ul> }.into_any()
        };
        view! {
            <div role="alert" class="blockers">
                <h3>{tr("Constats bloquants")}</h3>
                {body}
            </div>
        }
    });
    let marker = not_resolved.then(|| {
        view! { <p class="unresolved not-resolved" data-testid="not-resolved">{unresolved()}</p> }
    });
    view! {
        <section aria-label=tr("Formule") class="formula">
            <p class="formula-title mono">{tr("L_requise (\u{b5}m) = \u{3a3} segments mesur\u{e9}s + \u{3a3} r\u{e8}gles approuv\u{e9}es")}</p>
            <ol class="contributions">{rows}{unresolved_rows}</ol>
            {marker}
            <dl class="totals">
                <dt>{tr("Parcours mesur\u{e9}")}</dt>
                <dd>{value("measured-path", measured_shown(&result), units)}</dd>
                <dt class="total">{tr("Total requis")}</dt>
                <dd class="total">{value("required-length", result.required_length_um, units)}</dd>
            </dl>
            <div class="stock-card">
                <p class="eyebrow">{tr("Attribution magasin TKNL")}</p>
                {stock}
                {margin}
            </div>
            {blockers}
        </section>
    }
}

#[component]
pub fn FindingsPanel(findings: Vec<FindingDto>) -> impl IntoView {
    let sorted = sort_findings(&findings);
    let body = if sorted.is_empty() {
        view! { <p class="muted">{tr("Aucun constat.")}</p> }.into_any()
    } else {
        let items = sorted
            .into_iter()
            .map(|f| {
                let sev = severity_name(f.severity);
                view! {
                    <li class=format!("finding sev-{sev}") data-severity=sev>
                        <strong>{severity_label(f.severity)}</strong>" "<code>{f.code}</code>" "
                        <span class="muted">{f.subject}</span>
                        <p>{f.message}</p>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="findings">{items}</ul> }.into_any()
    };
    view! {
        <section aria-label=tr("Constats") class="pane-section">
            <h3 class="pane-title">{tr("Constats du moteur")}</h3>
            {body}
        </section>
    }
}

/// Rules & audit tab: the approved rules the core applied, with revision.
#[component]
pub fn RulesAudit(result: CalculationResultDto) -> impl IntoView {
    let rules: Vec<_> = result
        .contributions
        .iter()
        .filter_map(|c| match &c.source {
            ContributionSourceDto::Rule {
                rule_id,
                kind,
                revision,
            } => Some(view! {
                <li class="term rule">
                    <span class="mono">{rule_id.clone()}</span>
                    <span>{rule_kind_label(*kind)}" \u{b7} "{c.label.clone()}</span>
                    <span class="mono muted">{format!("{} {revision}", tr("r\u{e9}v."))}</span>
                </li>
            }),
            ContributionSourceDto::Segment { .. } => None,
        })
        .collect();
    let list = if rules.is_empty() {
        view! { <p class="muted">{tr("Aucune r\u{e8}gle approuv\u{e9}e appliqu\u{e9}e \u{e0} ce c\u{e2}ble.")}</p> }
            .into_any()
    } else {
        view! { <ul class="contributions">{rules}</ul> }.into_any()
    };
    view! {
        <div class="rules-audit">
            <h3 class="pane-title">{tr("R\u{e8}gles appliqu\u{e9}es")}</h3>
            {list}
            <p class="muted small">{tr("Les r\u{e8}gles non approuv\u{e9}es sont exclues du calcul et list\u{e9}es dans les constats. Historique des modifications : r\u{e9}visions et journal d'audit \u{e0} venir (M1.5).")}</p>
            <FindingsPanel findings=result.findings />
        </div>
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InspectorTab {
    #[default]
    Formula,
    Physical,
    Rules,
}

/// One label / value row of the summary block. A missing value shows a dash,
/// never a made-up one.
fn summary_row(id: &'static str, label: &'static str, value: Option<String>) -> impl IntoView {
    view! {
        <div class="kv">
            <span class="kv-label">{label}</span>
            <span class="kv-value mono" data-testid=id>{value.unwrap_or_else(|| "\u{2014}".to_string())}</span>
        </div>
    }
}

/// Right-hand inspector for the selected cable.
#[component]
pub fn Inspector(
    entry: RouteEntry,
    units: UnitMode,
    margin_um: Option<i64>,
    tab: RwSignal<InspectorTab>,
) -> impl IntoView {
    let ok = shows_resolved(&entry.result);
    let tab_button = move |t: InspectorTab, text: &'static str| {
        view! {
            <button
                type="button"
                role="tab"
                aria-selected=move || if tab.get() == t { "true" } else { "false" }
                on:click=move |_| tab.set(t)
            >
                {text}
            </button>
        }
    };
    let result = entry.result.clone();
    view! {
        <section aria-label=tr("Inspecteur c\u{e2}ble") class="inspector">
            <p class="eyebrow">{tr("Inspecteur c\u{e2}ble")}</p>
            <div class="inspector-head">
                <h2 class="mono">{entry.route_id.clone()}</h2>
                {if ok {
                    view! { <span class="chip ok">{tr("R\u{e9}solu")}</span> }.into_any()
                } else {
                    unresolved_badge().into_any()
                }}
            </div>
            <p class="muted small">{entry.label.clone()}</p>
            <section aria-label=tr("R\u{e9}sum\u{e9}") class="summary" data-testid="inspector-summary">
                <p class="eyebrow">{tr("R\u{e9}sum\u{e9}")}</p>
                {summary_row("insp-from", tr("De"), entry.from.clone())}
                {summary_row("insp-to", tr("\u{c0}"), entry.to.clone())}
                {summary_row("insp-type", tr("Type de c\u{e2}ble"), entry.cable_type.clone())}
                {summary_row("insp-connector", tr("Connecteur"), entry.connector.clone())}
                {summary_row("insp-notes", tr("Notes"), Some(entry.notes.clone()).filter(|n| !n.is_empty()))}
            </section>
            <div class="tabs" role="tablist">
                {tab_button(InspectorTab::Formula, tr("Formule \u{b5}m"))}
                {tab_button(InspectorTab::Physical, tr("Physique & AV"))}
                {tab_button(InspectorTab::Rules, tr("R\u{e8}gles & audit"))}
            </div>
            {move || match tab.get() {
                InspectorTab::Formula => {
                    view! { <Breakdown result=result.clone() units=units margin_um=margin_um.unwrap_or_default() /> }
                        .into_any()
                }
                InspectorTab::Physical => view! {
                    <NotBuilt
                        title=tr("Fiche physique et signal")
                        note=tr("R\u{e9}f\u{e9}rence fabricant, type de signal, att\u{e9}nuation, rayon de courbure et limites AV (HDMI 15 m, 12G-SDI 70 m, Dante 100 m) arrivent avec le catalogue de c\u{e2}bles (M1.4). Aucune valeur n'est invent\u{e9}e en attendant.")
                    />
                }
                .into_any(),
                InspectorTab::Rules => view! { <RulesAudit result=result.clone() /> }.into_any(),
            }}
        </section>
    }
}

/// Proportional strip of the selected cable's terms. Widths are the core's
/// integers handed to CSS `flex-grow`; the screen does no arithmetic.
#[component]
pub fn RouteStrip(result: CalculationResultDto) -> impl IntoView {
    let parts = result
        .contributions
        .iter()
        .map(|c| {
            let class = match c.source {
                ContributionSourceDto::Segment { .. } => "strip-part seg",
                ContributionSourceDto::Rule { .. } => "strip-part rule",
            };
            let grow = c.length_um.max(0).to_string();
            view! {
                <div class=class style:flex-grow=grow title=c.label.clone()>
                    <span class="mono">{c.label.clone()}</span>
                    <span class="mono small">{format_metres(c.length_um)}</span>
                </div>
            }
        })
        .collect_view();
    let gaps = result
        .unresolved_segments
        .iter()
        .map(|u| {
            view! {
                <div class="strip-part gap" title=u.reason.clone()>
                    <span class="mono">{format!("{} {}", tr("segment"), u.segment_id)}</span>
                    <span class="small">{unresolved()}</span>
                </div>
            }
        })
        .collect_view();
    view! {
        <div class="strip" aria-label=tr("Sch\u{e9}ma du parcours")>{parts}{gaps}</div>
    }
}
