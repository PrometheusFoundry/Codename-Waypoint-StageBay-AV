//! "Détails du parcours": the right-hand panel for a selected cable. Core
//! values only; fields the core does not provide yet are disabled controls
//! with an "à venir" chip. Nothing here adds or estimates a length.

use crate::components::*;
use crate::format::{UnitMode, format_length};
use crate::icons;
use crate::inspector::InspectorTab;
use cablepath_app_dto::{ContributionSourceDto, SeverityDto, StockSelectionDto};
use leptos::prelude::*;

/// A disabled select with an "à venir" chip naming the milestone.
fn concept_select(label: &'static str, milestone: &'static str) -> impl IntoView {
    view! {
        <div class="rd-row" data-testid="rd-concept">
            <label class="rd-field">
                <span class="rd-label">{label}</span>
                <select disabled=true aria-label=label><option>"\u{2014}"</option></select>
            </label>
            <span class="chip concept mini" title=format!("{label} : {milestone}")>"\u{e0} venir"</span>
        </div>
    }
}

/// One line of the calculation trace: `Some(true)` check, `Some(false)` cross,
/// `None` neutral (nothing to verify).
fn trace_line(state: Option<bool>, text: String) -> impl IntoView {
    let (class, icon, word) = match state {
        Some(true) => ("tr ok", icons::check_circle().into_any(), "oui"),
        Some(false) => ("tr bad", icons::x_circle().into_any(), "non"),
        None => ("tr na", icons::minus_circle().into_any(), "sans objet"),
    };
    view! {
        <li class=class>{icon}<span>{text}</span><span class="sr-only">{format!(" : {word}")}</span></li>
    }
}

/// Panel body for `Selection::Route`.
#[component]
pub fn RouteDetails(
    entry: RouteEntry,
    units: UnitMode,
    margin_um: Option<i64>,
    tab: RwSignal<InspectorTab>,
) -> impl IntoView {
    let r = entry.result.clone();
    let ok = shows_resolved(&r);
    let len = move |um: Option<i64>, id: &'static str| match (ok, um) {
        (true, Some(v)) => {
            view! { <strong class="mono" data-testid=id>{format_length(v, units)}</strong> }
                .into_any()
        }
        _ => view! { <strong class="unresolved" data-testid=id>{UNRESOLVED}</strong> }.into_any(),
    };
    let rules: Vec<_> = r
        .contributions
        .iter()
        .filter(|c| matches!(c.source, ContributionSourceDto::Rule { .. }))
        .collect();
    let rule_count = rules.len();
    let rule_rows = rules
        .iter()
        .map(|c| {
            view! {
                <li class="rd-rule">
                    <span>{c.label.clone()}</span>
                    <span class="mono">{format_length(c.length_um, units)}</span>
                </li>
            }
        })
        .collect_view();
    let rules_block = if rule_count == 0 {
        view! {
            <div class="rd-row">
                <span class="muted" data-testid="rd-no-rules">"aucune r\u{e8}gle appliqu\u{e9}e"</span>
                <span class="chip concept mini" title="Le mou en pourcentage arrive avec M2">"mou en % : \u{e0} venir (M2)"</span>
            </div>
        }
        .into_any()
    } else {
        view! { <ul class="rd-rules" data-testid="rd-rules">{rule_rows}</ul> }.into_any()
    };
    let stock = match (&r.stock, ok) {
        (
            StockSelectionDto::Selected {
                length_um,
                catalog_revision,
            },
            true,
        ) => view! {
            <span class="mono" data-testid="rd-stock">
                {format!("Touret {} ({})", format_length(*length_um, units.compact()), catalog_revision)}
            </span>
        }
        .into_any(),
        _ => view! { <strong class="unresolved" data-testid="rd-stock">{UNRESOLVED}</strong> }
            .into_any(),
    };
    // A result flagged resolved that fails `shows_resolved` is inconsistent:
    // no green check may contradict the NON RÉSOLU header.
    let consistent = ok || !r.resolved;
    let path_ok = consistent && r.measured_path_um.is_some() && r.unresolved_segments.is_empty();
    let stock_selected = ok && matches!(r.stock, StockSelectionDto::Selected { .. });
    let trace = [
        trace_line(Some(path_ok), "Parcours calcul\u{e9}".into()).into_any(),
        trace_line(
            (rule_count > 0).then_some(true),
            format!("R\u{e8}gles appliqu\u{e9}es ({rule_count})"),
        )
        .into_any(),
        trace_line(
            Some(stock_selected),
            "Longueur standard v\u{e9}rifi\u{e9}e".into(),
        )
        .into_any(),
        trace_line(
            Some(!r.findings.iter().any(|f| f.severity == SeverityDto::Error)),
            "Aucun constat bloquant".into(),
        )
        .into_any(),
    ];
    let status = if ok {
        view! { <span class="chip ok">"R\u{e9}solu"</span> }.into_any()
    } else {
        unresolved_badge().into_any()
    };
    let result = entry.result.clone();
    view! {
        <section class="route-details" aria-label="D\u{e9}tails du parcours" data-testid="route-details">
            <div class="rd-id">
                <h3 class="mono">{entry.route_id.clone()}</h3>
                {status}
                <p class="muted small" title=entry.label.clone()>{entry.label.clone()}</p>
            </div>
            <dl class="rd-totals">
                <dt>"Parcours mesur\u{e9}"</dt>
                <dd>{len(r.measured_path_um, "rd-measured")}</dd>
            </dl>
            <div class="rd-group">
                <p class="rd-label">"Mou / r\u{e8}gles"</p>
                {rules_block}
            </div>
            <dl class="rd-totals total">
                <dt>"Longueur totale"</dt>
                <dd>{len(r.required_length_um, "rd-total")}</dd>
            </dl>
            {concept_select("Type de c\u{e2}ble", "catalogue de c\u{e2}bles, M1.4")}
            {concept_select("Connecteur", "catalogue de c\u{e2}bles, M1.4")}
            {concept_select("Cheminement", "mappage des calques, M2.5")}
            <div class="rd-row std">
                <label>
                    <input type="checkbox" disabled=true prop:checked=stock_selected
                        data-testid="rd-std-check" aria-readonly="true" />
                    <span class="rd-label">"Longueur standard"</span>
                </label>
                {stock}
            </div>
            <label class="rd-notes">
                <span class="rd-label">"Notes"</span>
                <textarea disabled=true rows="2" aria-label="Notes"></textarea>
            </label>
            <span class="chip concept mini" title="Les notes ne sont pas enregistr\u{e9}es">"enregistrement des notes : \u{e0} venir"</span>
            <details class="rd-fold" open=true data-testid="rd-trace">
                <summary>"Trace de calcul"</summary>
                <ul class="rd-trace">{trace}</ul>
            </details>
            <details class="rd-fold" data-testid="rd-formula">
                <summary>"Formule d\u{e9}taill\u{e9}e (\u{b5}m)"</summary>
                <RouteStrip result=result />
                <Inspector entry=entry units=units margin_um=margin_um tab=tab />
            </details>
        </section>
    }
}
