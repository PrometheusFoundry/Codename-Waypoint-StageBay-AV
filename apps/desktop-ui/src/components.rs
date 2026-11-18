//! CablePath AV Command Center (layout from Mubeen's "Waypoint Project
//! Dashboard" mock-up): title bar, toolbar, left panel (cables, CAD layers),
//! centre (route schematic, plan), right inspector (formula, physical/AV,
//! rules & audit) and the bottom takeoff drawer.
//!
//! The screen shows core values only. It never adds, subtracts or estimates a
//! length: totals and margins come from `cablepath_domain::summarize` through
//! the snapshot. Parts that are not built yet are labelled empty panels,
//! never sample numbers.

use crate::findings::{severity_label, severity_name, sort_findings};
use crate::format::{UnitMode, format_length, format_metres, rule_kind_label};
use crate::icons;
use cablepath_app_dto::{
    CalculationResultDto, ContributionSourceDto, FindingDto, RouteSummary, SeverityDto,
    StockSelectionDto, TakeoffSummaryDto,
};
use leptos::prelude::*;

/// One selectable route with the core result shown for it.
#[derive(Clone, Debug, PartialEq)]
pub struct RouteEntry {
    pub route_id: String,
    pub label: String,
    pub result: CalculationResultDto,
}

/// The single rule for "may this result be shown as resolved": the core's
/// `resolved` flag AND every value it implies. Anything else (including
/// inconsistent input such as `resolved: true` with a null length) is shown as
/// unresolved.
pub fn shows_resolved(r: &CalculationResultDto) -> bool {
    r.resolved
        && r.required_length_um.is_some()
        && r.measured_path_um.is_some()
        && matches!(r.stock, StockSelectionDto::Selected { .. })
        && r.unresolved_segments.is_empty()
        && !r.findings.iter().any(|f| f.severity == SeverityDto::Error)
}

/// The sample-data banner shows when any route summary is flagged synthetic by
/// the backend (never inferred from a label).
pub fn any_synthetic(routes: &[RouteSummary]) -> bool {
    routes.iter().any(|r| r.synthetic)
}

/// Shown wherever a length is not resolved.
pub const UNRESOLVED: &str = "NON R\u{c9}SOLU";

fn unresolved_badge() -> impl IntoView {
    view! { <span class="chip bad">{UNRESOLVED}</span> }
}

#[component]
pub fn RouteList(
    entries: Vec<RouteEntry>,
    selected: Signal<Option<String>>,
    on_select: Callback<String>,
    #[prop(optional)] filter: Option<Signal<String>>,
) -> impl IntoView {
    let count = entries.len();
    let items = entries
        .into_iter()
        .map(|e| {
            let id = e.route_id.clone();
            let id2 = e.route_id.clone();
            let haystack = format!("{} {}", e.route_id, e.label).to_lowercase();
            let ok = shows_resolved(&e.result);
            let (dot, badge) = if ok {
                ("dot ok", view! { <span class="chip ok">"R\u{e9}solu"</span> }.into_any())
            } else {
                ("dot bad", unresolved_badge().into_any())
            };
            let hidden = move || {
                filter.is_some_and(|f| {
                    let q = f.get().trim().to_lowercase();
                    !q.is_empty() && !haystack.contains(&q)
                })
            };
            view! {
                <li class:hidden=hidden>
                    <button
                        type="button"
                        aria-current=move || (selected.get().as_deref() == Some(id.as_str())).then_some("true")
                        on:click=move |_| on_select.run(id2.clone())
                    >
                        <span class=dot aria-hidden="true"></span>
                        <span class="cable-id mono">{e.route_id.clone()}</span>
                        <span class="cable-label" title=e.label.clone()>{e.label.clone()}</span>
                        {badge}
                    </button>
                </li>
            }
        })
        .collect_view();
    view! {
        <nav aria-label="C\u{e2}bles" class="pane-section">
            <h2 class="pane-title">"C\u{e2}bles du projet" <span class="muted">{count}</span></h2>
            <ul class="route-list">{items}</ul>
        </nav>
    }
}

fn value(id: &'static str, um: Option<i64>, units: UnitMode) -> impl IntoView {
    match um {
        None => {
            view! { <strong data-testid=id class="unresolved">{UNRESOLVED}</strong> }.into_any()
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
                    <span class="term-label">{format!("segment {}", u.segment_id)}<br /><span class="muted">{u.reason.clone()}</span></span>
                    <span class="muted mono src">{format!("{} \u{b7} {}", u.segment_id, u.source)}</span>
                    <strong class="unresolved">{UNRESOLVED}</strong>
                </li>
            }
        })
        .collect_view();
    let stock = match &result.stock {
        StockSelectionDto::Selected {
            length_um,
            catalog_revision,
        } => view! {
            <strong data-testid="selected-stock" class="mono">
                {format_length(*length_um, units)}" "<span class="muted">"("{catalog_revision.clone()}")"</span>
            </strong>
        }
        .into_any(),
        StockSelectionDto::Unresolved => {
            view! { <strong data-testid="selected-stock" class="unresolved">{UNRESOLVED}</strong> }
                .into_any()
        }
    };
    let margin = (!not_resolved).then_some(margin_um).flatten().map(|m| {
        view! {
            <p class="margin">
                <span class="mono" data-testid="stock-margin">{format!("+{}", format_metres(m))}</span>" de marge (touret moins longueur requise)"
            </p>
        }
    });
    let blockers = not_resolved.then(|| {
        let body = if blocking.is_empty() {
            view! { <p>"Le r\u{e9}sultat n'est pas r\u{e9}solu, mais le moteur n'a signal\u{e9} aucune erreur. N'utilisez pas ces valeurs."</p> }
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
                <h3>"Constats bloquants"</h3>
                {body}
            </div>
        }
    });
    let marker = not_resolved.then(|| {
        view! { <p class="unresolved not-resolved" data-testid="not-resolved">{UNRESOLVED}</p> }
    });
    view! {
        <section aria-label="Formule" class="formula">
            <p class="formula-title mono">"L_requise (\u{b5}m) = \u{3a3} segments mesur\u{e9}s + \u{3a3} r\u{e8}gles approuv\u{e9}es"</p>
            <ol class="contributions">{rows}{unresolved_rows}</ol>
            {marker}
            <dl class="totals">
                <dt>"Parcours mesur\u{e9}"</dt>
                <dd>{value("measured-path", result.measured_path_um, units)}</dd>
                <dt class="total">"Total requis"</dt>
                <dd class="total">{value("required-length", result.required_length_um, units)}</dd>
            </dl>
            <div class="stock-card">
                <p class="eyebrow">"Attribution magasin TKNL"</p>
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
        view! { <p class="muted">"Aucun constat."</p> }.into_any()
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
        <section aria-label="Constats" class="pane-section">
            <h3 class="pane-title">"Constats du moteur"</h3>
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
                    <span class="mono muted">{format!("r\u{e9}v. {revision}")}</span>
                </li>
            }),
            ContributionSourceDto::Segment { .. } => None,
        })
        .collect();
    let list = if rules.is_empty() {
        view! { <p class="muted">"Aucune r\u{e8}gle approuv\u{e9}e appliqu\u{e9}e \u{e0} ce c\u{e2}ble."</p> }
            .into_any()
    } else {
        view! { <ul class="contributions">{rules}</ul> }.into_any()
    };
    view! {
        <div class="rules-audit">
            <h3 class="pane-title">"R\u{e8}gles appliqu\u{e9}es"</h3>
            {list}
            <p class="muted small">"Les r\u{e8}gles non approuv\u{e9}es sont exclues du calcul et list\u{e9}es dans les constats. Historique des modifications : r\u{e9}visions et journal d'audit \u{e0} venir (M1.5)."</p>
            <FindingsPanel findings=result.findings />
        </div>
    }
}

/// An honest empty state for a part of the design that is not built yet.
#[component]
pub fn NotBuilt(title: &'static str, note: &'static str) -> impl IntoView {
    view! {
        <div class="not-built" data-testid="not-built">
            <p class="eyebrow">{title}</p>
            <p class="muted small">{note}</p>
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
        <aside aria-label="Inspecteur c\u{e2}ble" class="pane right">
            <p class="eyebrow">"Inspecteur c\u{e2}ble"</p>
            <div class="inspector-head">
                <h2 class="mono">{entry.route_id.clone()}</h2>
                {if ok {
                    view! { <span class="chip ok">"R\u{e9}solu"</span> }.into_any()
                } else {
                    unresolved_badge().into_any()
                }}
            </div>
            <p class="muted small">{entry.label.clone()}</p>
            <div class="tabs" role="tablist">
                {tab_button(InspectorTab::Formula, "Formule \u{b5}m")}
                {tab_button(InspectorTab::Physical, "Physique & AV")}
                {tab_button(InspectorTab::Rules, "R\u{e8}gles & audit")}
            </div>
            {move || match tab.get() {
                InspectorTab::Formula => {
                    view! { <Breakdown result=result.clone() units=units margin_um=margin_um.unwrap_or_default() /> }
                        .into_any()
                }
                InspectorTab::Physical => view! {
                    <NotBuilt
                        title="Fiche physique et signal"
                        note="R\u{e9}f\u{e9}rence fabricant, type de signal, att\u{e9}nuation, rayon de courbure et limites AV (HDMI 15 m, 12G-SDI 70 m, Dante 100 m) arrivent avec le catalogue de c\u{e2}bles (M1.4). Aucune valeur n'est invent\u{e9}e en attendant."
                    />
                }
                .into_any(),
                InspectorTab::Rules => view! { <RulesAudit result=result.clone() /> }.into_any(),
            }}
        </aside>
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
                    <span class="mono">{format!("segment {}", u.segment_id)}</span>
                    <span class="small">{UNRESOLVED}</span>
                </div>
            }
        })
        .collect_view();
    view! {
        <div class="strip" aria-label="Sch\u{e9}ma du parcours">{parts}{gaps}</div>
    }
}

/// Canvas-style KPI ribbon: the core's project totals. Only resolved routes
/// count; the UI adds nothing.
#[component]
pub fn KpiRibbon(summary: Option<TakeoffSummaryDto>, units: Signal<UnitMode>) -> impl IntoView {
    let Some(s) = summary else {
        return view! { <section class="kpi-grid" aria-label="Indicateurs"></section> }.into_any();
    };
    let total = match (s.resolved_count, s.total_required_resolved_um) {
        (0, _) => view! { <span class="value muted">"\u{2014}"</span> }.into_any(),
        (_, Some(t)) => view! { <span class="value mono" data-testid="takeoff-total">{move || format_length(t, units.get())}</span> }.into_any(),
        (_, None) => view! { <span class="value unresolved" data-testid="takeoff-total">"D\u{c9}PASSEMENT 2^53 \u{b5}m"</span> }.into_any(),
    };
    let stock = if s.stock.is_empty() {
        "\u{2014}".to_string()
    } else {
        s.stock
            .iter()
            .map(|l| {
                format!(
                    "{} \u{d7} {} ({})",
                    l.count,
                    format_metres(l.length_um),
                    l.catalog_revision
                )
            })
            .collect::<Vec<_>>()
            .join(" \u{b7} ")
    };
    let unresolved = s.unresolved_route_ids.len();
    view! {
        <section class="kpi-grid" aria-label="Indicateurs">
            <div class="kpi-card total"><span class="label">"C\u{e2}bles"</span><span class="value" data-testid="kpi-routes">{s.route_count}</span></div>
            <div class="kpi-card verified"><span class="label">"R\u{e9}solus"</span><span class="value" data-testid="kpi-resolved">{s.resolved_count}</span></div>
            <div class="kpi-card blocked">
                <span class="label">"Non r\u{e9}solus"</span>
                <span class="value" data-testid="takeoff-unresolved">{unresolved}</span>
                <span class="hint">"exclus du total"</span>
            </div>
            <div class="kpi-card overall"><span class="label">"Total requis (r\u{e9}solus)"</span>{total}</div>
            <div class="kpi-card proposed"><span class="label">"Stock requis"</span><span class="value small-value mono" data-testid="takeoff-stock">{stock}</span></div>
        </section>
    }
    .into_any()
}

/// Canvas-style donut: resolved vs unresolved cable counts (a count ratio
/// for drawing only; no length is involved).
#[component]
pub fn StatusDonut(resolved: u32, unresolved: u32) -> impl IntoView {
    const R: f64 = 34.0;
    let circ = 2.0 * std::f64::consts::PI * R;
    let total = resolved + unresolved;
    let arc = |n: u32| {
        if total == 0 {
            0.0
        } else {
            circ * f64::from(n) / f64::from(total)
        }
    };
    let (ok, bad) = (arc(resolved), arc(unresolved));
    view! {
        <section class="pane-section donut-panel" aria-label="Distribution des statuts">
            <div class="chart-container">
                <svg class="donut-svg" viewBox="0 0 100 100" role="img" aria-label=format!("{resolved} r\u{e9}solus, {unresolved} non r\u{e9}solus")>
                    <circle class="donut-circle track" cx="50" cy="50" r="34"></circle>
                    <circle class="donut-circle ok" cx="50" cy="50" r="34" stroke-dasharray=format!("{ok:.1} {circ:.1}") stroke-dashoffset="0"></circle>
                    <circle class="donut-circle bad" cx="50" cy="50" r="34" stroke-dasharray=format!("{bad:.1} {circ:.1}") stroke-dashoffset=format!("{:.1}", -ok)></circle>
                </svg>
                <ul class="legend">
                    <li class="legend-item"><span><span class="legend-indicator ok"></span>"R\u{e9}solus"</span><span class="mono" data-testid="donut-resolved">{resolved}</span></li>
                    <li class="legend-item"><span><span class="legend-indicator bad"></span>"Non r\u{e9}solus"</span><span class="mono" data-testid="donut-unresolved">{unresolved}</span></li>
                </ul>
            </div>
        </section>
    }
}

/// Bottom takeoff drawer: per-cable bordereau, footer controls and exports.
#[component]
pub fn TakeoffDrawer(
    summary: Option<TakeoffSummaryDto>,
    entries: Vec<RouteEntry>,
    units: Signal<UnitMode>,
    open: RwSignal<bool>,
    on_select: Callback<String>,
) -> impl IntoView {
    let margins = summary.map(|s| s.margins).unwrap_or_default();
    let rows = entries
        .into_iter()
        .map(|e| {
            let id = e.route_id.clone();
            let ok = shows_resolved(&e.result);
            let margin = margins
                .iter()
                .find(|m| m.route_id == e.route_id)
                .map(|m| m.margin_um);
            let required = e.result.required_length_um;
            let stock = match &e.result.stock {
                StockSelectionDto::Selected { length_um, .. } if ok => Some(*length_um),
                _ => None,
            };
            view! {
                <tr on:click=move |_| on_select.run(id.clone())>
                    <td class="mono">{e.route_id.clone()}</td>
                    <td>{e.label.clone()}</td>
                    <td class="mono num">{move || match (ok, required) { (true, Some(v)) => format_length(v, units.get()), _ => UNRESOLVED.to_string() }}</td>
                    <td class="mono num">{stock.map(format_metres).unwrap_or_else(|| "\u{2014}".into())}</td>
                    <td class="mono num">{margin.filter(|_| ok).map(|m| format!("+{}", format_metres(m))).unwrap_or_else(|| "\u{2014}".into())}</td>
                    <td>{if ok { view! { <span class="chip ok">"R\u{e9}solu"</span> }.into_any() } else { unresolved_badge().into_any() }}</td>
                </tr>
            }
        })
        .collect_view();
    view! {
        <footer class="drawer" class:open=move || open.get() aria-label="Tiroir takeoff">
            <div class="drawer-bar">
                <button type="button" class="drawer-toggle" aria-expanded=move || if open.get() { "true" } else { "false" } on:click=move |_| open.update(|o| *o = !*o)>
                    {move || if open.get() { icons::chevron_down().into_any() } else { icons::chevron_up().into_any() }}
                    "Tiroir takeoff"
                </button>
                <span class="ctrl-pill" data-testid="pill-units">{move || format!("Unit\u{e9}s : {}", units.get().label())}</span>
                <span class="ctrl-pill muted" data-testid="pill-zoom" title="Le plan CAO n'est pas encore construit (M3.1)">"Zoom : \u{2014}"</span>
                <span class="ctrl-pill muted" data-testid="pill-coords" title="Aucune g\u{e9}om\u{e9}trie r\u{e9}elle tant que l'import DXF n'existe pas (M2.3)">"Coordonn\u{e9}es : \u{2014}"</span>
                <span class="spacer"></span>
                <span class="eyebrow">"Exports"</span>
                <button type="button" class="export" disabled=true title="Pas encore construit (M5)">"XLSX"</button>
                <button type="button" class="export" disabled=true title="Pas encore construit (M5)">"PDF A1"</button>
                <button type="button" class="export" disabled=true title="Pas encore construit (M5)">"CSV \u{e9}tiquettes"</button>
            </div>
            <div class="drawer-body" data-testid="takeoff-table">
                <div class="drawer-scroll">
                    <table class="table">
                        <thead><tr><th>"C\u{e2}ble"</th><th>"Libell\u{e9}"</th><th class="num">"Requis"</th><th class="num">"Touret"</th><th class="num">"Marge"</th><th>"Statut"</th></tr></thead>
                        <tbody>{rows}</tbody>
                    </table>
                </div>
            </div>
        </footer>
    }
}

/// A project action from the toolbar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectAction {
    New,
    Open,
    SaveDemo,
}

impl ProjectAction {
    /// The Tauri command behind the action.
    pub fn command(self) -> &'static str {
        match self {
            ProjectAction::New => "create_project",
            ProjectAction::Open => "open_project",
            ProjectAction::SaveDemo => "save_synthetic_demo",
        }
    }
}

/// Project toolbar: a `.cablepath` folder path plus New / Open / Save demo.
/// Renders nothing when no backend is available (demo builds). The path is a
/// plain text field; the core validates it.
#[component]
pub fn ProjectToolbar(
    available: bool,
    path: RwSignal<String>,
    active_path: Signal<Option<String>>,
    error: Signal<Option<String>>,
    busy: Signal<bool>,
    on_action: Callback<(ProjectAction, String)>,
) -> impl IntoView {
    if !available {
        return ().into_any();
    }
    let set_path = path.write_only();
    let button = move |action: ProjectAction, text: &'static str| {
        view! {
            <button
                type="button"
                disabled=move || busy.get()
                on:click=move |_| on_action.run((action, path.get_untracked()))
            >
                {text}
            </button>
        }
    };
    view! {
        <section aria-label="Projet" class="project-toolbar">
            <label>
                <span class="eyebrow">"Projet (.cablepath)"</span>
                <input
                    type="text"
                    class="mono"
                    data-testid="project-path"
                    placeholder="C:\\Projets\\Salle517.cablepath"
                    value=path.get_untracked()
                    prop:value=move || path.get()
                    on:input=move |ev| set_path.set(event_target_value(&ev))
                />
            </label>
            {button(ProjectAction::New, "Nouveau projet")}
            {button(ProjectAction::Open, "Ouvrir")}
            {button(ProjectAction::SaveDemo, "Enregistrer la d\u{e9}mo synth\u{e9}tique")}
            <p class="muted small" data-testid="active-project">
                {move || match active_path.get() {
                    Some(p) => format!("Projet actif : {p}"),
                    None => "Projet actif : \u{e9}chantillon synth\u{e9}tique int\u{e9}gr\u{e9} (non enregistr\u{e9})".to_string(),
                }}
            </p>
            {move || error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="project-error">{e}</p> })}
        </section>
    }
    .into_any()
}

/// A snapshot split for the screen: entries, the synthetic flag and the core
/// totals.
#[derive(Clone, Debug, PartialEq)]
pub struct Loaded {
    pub entries: Vec<RouteEntry>,
    pub synthetic: bool,
    pub summary: TakeoffSummaryDto,
}

/// Pairs each route with its result from one snapshot. A count or id
/// mismatch is an error; the banner flag comes from the route summaries.
pub fn entries_from_snapshot(
    snapshot: cablepath_app_dto::ProjectSnapshotDto,
) -> Result<(Vec<RouteEntry>, bool), String> {
    loaded_from_snapshot(snapshot).map(|l| (l.entries, l.synthetic))
}

/// Like [`entries_from_snapshot`], keeping the core's project totals.
pub fn loaded_from_snapshot(
    snapshot: cablepath_app_dto::ProjectSnapshotDto,
) -> Result<Loaded, String> {
    let synthetic = any_synthetic(&snapshot.routes);
    if snapshot.routes.len() != snapshot.results.len() {
        return Err(format!(
            "le moteur a renvoy\u{e9} {} r\u{e9}sultats pour {} c\u{e2}bles",
            snapshot.results.len(),
            snapshot.routes.len()
        ));
    }
    let mut entries = Vec::new();
    for (summary, result) in snapshot.routes.into_iter().zip(snapshot.results) {
        if result.route_id != summary.route_id {
            return Err(format!(
                "le moteur a renvoy\u{e9} le c\u{e2}ble {} pour le c\u{e2}ble demand\u{e9} {}",
                result.route_id, summary.route_id
            ));
        }
        entries.push(RouteEntry {
            route_id: summary.route_id,
            label: summary.label,
            result,
        });
    }
    Ok(Loaded {
        entries,
        synthetic,
        summary: snapshot.summary,
    })
}

/// Title bar badges: what is true now, never the design's target state.
fn title_bar(project: String, engine: Option<String>) -> impl IntoView {
    view! {
        <header class="titlebar">
            <div class="brand">
                <span class="logo" aria-hidden="true">{icons::brand()}</span>
                <h1>"CablePath AV"</h1>
            </div>
            <span class="project-name mono" data-testid="project-name" title=project.clone()>
                {crate::format::project_folder_name(&project).to_string()}
            </span>
            <span class="spacer"></span>
            <span class="chip ok" title="Aucune permission r\u{e9}seau ; CSP limit\u{e9}e \u{e0} l'application"><span class="dot ok" aria-hidden="true"></span>"Hors-ligne"</span>
            <span class="chip warn" title="Les r\u{e9}visions fig\u{e9}es arrivent avec M1.5">"Brouillon \u{b7} non fig\u{e9}"</span>
            <span class="muted mono" data-testid="engine-version">{engine.map(|v| format!("Moteur {v}"))}</span>
        </header>
    }
}

/// Screen body. `synthetic` shows the SYNTHETIC SAMPLE DATA banner.
#[component]
pub fn AppView(
    entries: Vec<RouteEntry>,
    synthetic: bool,
    error: Option<String>,
    #[prop(optional)] summary: Option<TakeoffSummaryDto>,
    #[prop(optional)] project: Option<String>,
    #[prop(optional)] toolbar: Option<AnyView>,
    /// Replaces the "Plan CAO 2D" placeholder when a drawing is open.
    #[prop(optional)]
    plan: Option<AnyView>,
    /// Replaces the CAD layer/block placeholders when a drawing is open.
    #[prop(optional)]
    inventory: Option<AnyView>,
    /// Route selected first (default: the first route).
    #[prop(optional)]
    initial_selected: Option<String>,
) -> impl IntoView {
    let first = initial_selected
        .filter(|id| entries.iter().any(|e| &e.route_id == id))
        .or_else(|| entries.first().map(|e| e.route_id.clone()));
    let (selected, set_selected) = signal(first);
    let units = RwSignal::new(UnitMode::Both);
    let tab = RwSignal::new(InspectorTab::Formula);
    let drawer = RwSignal::new(false);
    let search = RwSignal::new(String::new());
    let search_ref = NodeRef::<leptos::html::Input>::new();
    let list = entries.clone();
    let table = entries.clone();
    let all = StoredValue::new(entries);
    let margins = StoredValue::new(summary.clone().map(|s| s.margins).unwrap_or_default());
    let engine = all.with_value(|v| v.first().map(|e| e.result.engine_version.clone()));
    let blocking_routes =
        all.with_value(|v| v.iter().filter(|e| !shows_resolved(&e.result)).count());
    let current = move || {
        let sel = selected.get()?;
        all.with_value(|v| v.iter().find(|e| e.route_id == sel).cloned())
    };
    let select = Callback::new(move |id| set_selected.set(Some(id)));

    #[cfg(target_arch = "wasm32")]
    {
        // Ctrl+K: search cables. Escape: close the takeoff drawer.
        let handle = window_event_listener(leptos::ev::keydown, move |ev| {
            if (ev.ctrl_key() || ev.meta_key()) && ev.key().eq_ignore_ascii_case("k") {
                ev.prevent_default();
                if let Some(input) = search_ref.get() {
                    let _ = input.focus();
                }
            } else if ev.key() == "Escape" {
                drawer.set(false);
            }
        });
        on_cleanup(move || handle.remove());
    }

    let unit_button = move |m: UnitMode| {
        view! {
            <button type="button" aria-pressed=move || if units.get() == m { "true" } else { "false" } on:click=move |_| units.set(m)>
                {m.label()}
            </button>
        }
    };
    let project_name = project.filter(|p| !p.is_empty()).unwrap_or_else(|| {
        if synthetic {
            "\u{c9}chantillon synth\u{e9}tique int\u{e9}gr\u{e9}".into()
        } else {
            "Aucun projet".into()
        }
    });
    view! {
        <div class="cc">
            {title_bar(project_name, engine)}
            <div class="toolbar" role="toolbar" aria-label="Commandes">
                <div class="seg-control" role="group" aria-label="Unit\u{e9}s">
                    <span class="eyebrow">"Unit\u{e9}"</span>
                    {unit_button(UnitMode::Metres)}
                    {unit_button(UnitMode::Micrometres)}
                    {unit_button(UnitMode::Both)}
                </div>
                {toolbar}
                <label class="search">
                    {icons::search()}
                    <input type="search" class="mono" node_ref=search_ref aria-label="Rechercher un c\u{e2}ble" placeholder="ID ou libell\u{e9} (Ctrl+K)"
                        prop:value=move || search.get()
                        on:input=move |ev| search.set(event_target_value(&ev)) />
                </label>
            </div>
            {synthetic.then(|| view! { <p class="synthetic-banner" role="note">"SYNTHETIC SAMPLE DATA \u{b7} DONN\u{c9}ES D'EXEMPLE SYNTH\u{c9}TIQUES"</p> })}
            {error.map(|e| view! { <p role="alert" class="blockers app-error">{e}</p> })}
            <KpiRibbon summary=summary.clone() units=units.into() />
            <main class="workspace">
                <aside class="pane left" aria-label="Panneau projet">
                    {summary.clone().map(|s| view! { <StatusDonut resolved=s.resolved_count unresolved=s.unresolved_route_ids.len() as u32 /> }.into_any())}
                    <RouteList entries=list selected=selected.into() on_select=select filter=Signal::from(search) />
                    {match inventory {
                        Some(v) => v,
                        None => view! {
                            <NotBuilt title="Calques CAO (DXF)" note="Import DXF dans l'application : M2.3. Validation sur un vrai plan bloqu\u{e9}e par B1 (\u{e9}chantillon autoris\u{e9})." />
                    <NotBuilt title="Blocs \u{e9}quipements (INSERT)" note="Liste des blocs, poign\u{e9}es CAO et empreinte SHA-256 de l'original : M1.3 et M2.3." />
                        }.into_any(),
                    }}
                </aside>
                <section class="pane center" aria-label="Espace de travail">
                    <div class="pill-row">
                        <span class="pill">"Sch\u{e9}ma du parcours \u{b7} valeurs du moteur"</span>
                        {(blocking_routes > 0).then(|| view! { <span class="pill bad" data-testid="blocking-count">{format!("{blocking_routes} c\u{e2}ble(s) non r\u{e9}solu(s)")}</span> })}
                        {move || selected.get().map(|s| view! { <span class="pill sel mono">"S\u{e9}lection : "{s}</span> })}
                    </div>
                    {move || current().map(|e| view! { <RouteStrip result=e.result /> })}
                    <div class="plan">
                        {match plan {
                            Some(p) => p,
                            None => view! { <NotBuilt title="Plan CAO 2D" note="Aucun dessin ouvert. Le plan, les calques et le tra\u{e7}age des c\u{e2}bles s'affichent quand un DXF est import\u{e9}. Rien n'est dessin\u{e9} sans g\u{e9}om\u{e9}trie r\u{e9}elle." /> }.into_any(),
                        }}
                    </div>
                </section>
                {move || match current() {
                    Some(e) => {
                        let m = margins.with_value(|v| v.iter().find(|m| m.route_id == e.route_id).map(|m| m.margin_um));
                        view! { <Inspector entry=e units=units.get() margin_um=m tab=tab /> }.into_any()
                    }
                    None => view! { <aside class="pane right"><p class="muted">"Aucun c\u{e2}ble s\u{e9}lectionn\u{e9}."</p></aside> }.into_any(),
                }}
            </main>
            <TakeoffDrawer summary=summary entries=table units=units.into() open=drawer on_select=select />
        </div>
    }
}

/// Browser/demo build: the committed synthetic snapshot (generated by the
/// core) until the SYNTHETIC venue drawing is opened; then the routes traced
/// on it, calculated by the core.
#[cfg(all(feature = "demo", not(feature = "tauri")))]
#[component]
pub fn App() -> impl IntoView {
    use crate::plan::PlanView;
    use crate::plan_demo;
    let plan: RwSignal<Option<cablepath_cad::Plan>> = RwSignal::new(None);
    let traced: RwSignal<Vec<cablepath_cad::TracedRoute>> = RwSignal::new(Vec::new());
    let picks = RwSignal::new(Vec::<String>::new());
    let tracing = RwSignal::new(false);
    let plan_error: RwSignal<Option<String>> = RwSignal::new(None);
    let open_plan = move |_| match plan_demo::venue_plan() {
        Ok(p) => {
            plan_error.set(None);
            plan.set(Some(p));
        }
        Err(e) => plan_error.set(Some(e)),
    };
    let on_finish = Callback::new(move |()| {
        let result = plan.with_untracked(|p| {
            p.as_ref().map(|p| {
                traced.with_untracked(|t| picks.with_untracked(|k| plan_demo::trace_next(p, t, k)))
            })
        });
        match result {
            Some(Ok(route)) => {
                traced.update(|t| t.push(route));
                picks.set(Vec::new());
                tracing.set(false);
                plan_error.set(None);
            }
            Some(Err(e)) => plan_error.set(Some(e)),
            None => {}
        }
    });
    let traced_paths = Signal::derive(move || traced.with(|t| plan_demo::traced_paths(t)));
    move || match plan.get() {
        None => {
            let open = view! {
                <div class="plan-empty">
                    <NotBuilt title="Plan CAO 2D" note="Aucun dessin ouvert. Exportez le DWG en DXF depuis AutoCAD (Enregistrer sous \u{2192} DXF), puis importez-le." />
                    <button type="button" class="btn primary" data-testid="open-demo-plan" on:click=open_plan>
                        {icons::map()}
                        "Ouvrir le plan de d\u{e9}mo (DXF synth\u{e9}tique)"
                    </button>
                    {move || plan_error.get().map(|e| view! { <p role="alert" class="blockers">{e}</p> })}
                </div>
            }
            .into_any();
            match crate::api::fixture_snapshot().and_then(loaded_from_snapshot) {
                Ok(l) => view! { <AppView entries=l.entries synthetic=l.synthetic error=None summary=l.summary plan=open /> }
                    .into_any(),
                Err(e) => view! { <AppView entries=Vec::new() synthetic=false error=Some(e) plan=open /> }.into_any(),
            }
        }
        Some(p) => {
            let l = traced.with(|t| plan_demo::loaded(t));
            let last = traced.with(|t| t.last().map(|r| r.route.id.clone()));
            let view_plan = view! {
                <PlanView plan=plan_demo::plan_dto(&p) picks=picks tracing=tracing traced=traced_paths
                    route_layers=plan_demo::ROUTE_LAYERS.iter().map(|l| l.to_string()).collect()
                    error=plan_error.into() on_finish=on_finish />
            }
            .into_any();
            view! {
                <AppView entries=l.entries synthetic=true error=None summary=l.summary
                    project=p.file_name.clone() plan=view_plan initial_selected=last.unwrap_or_default()
                    inventory=view! { <crate::plan::PlanInventory plan=plan_demo::plan_dto(&p) /> }.into_any() />
            }
            .into_any()
        }
    }
}

/// Tauri build: every value comes from the backend over `invoke`. While a
/// drawing is open, the screen shows its traced routes (results and totals
/// from the core); closing it returns to the active project.
#[cfg(feature = "tauri")]
#[component]
pub fn App() -> impl IntoView {
    use crate::plan::{PlanInventory, PlanToolbar, PlanView};
    use cablepath_app_dto::PlanStateDto;
    let state: RwSignal<Option<Result<Loaded, String>>> = RwSignal::new(None);
    let path = RwSignal::new(String::new());
    let active: RwSignal<Option<String>> = RwSignal::new(None);
    let toolbar_error: RwSignal<Option<String>> = RwSignal::new(None);
    let busy = RwSignal::new(true);
    let plan_state: RwSignal<Option<PlanStateDto>> = RwSignal::new(None);
    let dxf_path = RwSignal::new(String::new());
    let picks = RwSignal::new(Vec::<String>::new());
    let tracing = RwSignal::new(false);
    let plan_error: RwSignal<Option<String>> = RwSignal::new(None);
    leptos::task::spawn_local(async move {
        let loaded = crate::api::project_snapshot()
            .await
            .and_then(loaded_from_snapshot);
        state.set(Some(loaded));
        busy.set(false);
    });
    let on_action = Callback::new(move |(action, typed): (ProjectAction, String)| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        leptos::task::spawn_local(async move {
            let typed = typed.trim().to_string();
            // One round trip: the backend switches only after it has every
            // result, so on failure both sides stay on the previous project.
            let result = crate::api::project_command(action.command(), &typed)
                .await
                .and_then(loaded_from_snapshot);
            match result {
                Ok(loaded) => {
                    toolbar_error.set(None);
                    active.set(Some(typed));
                    state.set(Some(Ok(loaded)));
                    // The project is shown again, so the drawing is closed.
                    if plan_state.get_untracked().is_some() {
                        let _ = crate::api::close_plan().await;
                        plan_state.set(None);
                    }
                }
                Err(e) => toolbar_error.set(Some(e)),
            }
            busy.set(false);
        });
    });
    // Every plan command returns the whole drawing state; on failure the
    // previous state stays and the picks are kept.
    let plan_command = Callback::new(move |(cmd, args): (&'static str, serde_json::Value)| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        leptos::task::spawn_local(async move {
            match crate::api::plan_command(cmd, args).await {
                Ok(st) => {
                    plan_error.set(None);
                    picks.set(Vec::new());
                    tracing.set(false);
                    plan_state.set(Some(st));
                }
                Err(e) => plan_error.set(Some(e)),
            }
            busy.set(false);
        });
    });
    let on_open_dxf = Callback::new(move |p: String| {
        plan_command.run(("open_dxf", crate::api::open_dxf_args(p.trim())))
    });
    let on_demo =
        Callback::new(move |()| plan_command.run(("open_demo_plan", serde_json::json!({}))));
    let on_undo =
        Callback::new(move |()| plan_command.run(("undo_plan_route", serde_json::json!({}))));
    let on_finish = Callback::new(move |()| {
        let p = picks.get_untracked();
        plan_command.run(("trace_plan_route", crate::api::trace_args(&p)))
    });
    let on_close = Callback::new(move |()| {
        leptos::task::spawn_local(async move {
            match crate::api::close_plan().await {
                Ok(()) => {
                    plan_error.set(None);
                    picks.set(Vec::new());
                    tracing.set(false);
                    plan_state.set(None);
                }
                Err(e) => plan_error.set(Some(e)),
            }
        });
    });
    let plan_open = Signal::derive(move || plan_state.with(Option::is_some));
    let can_undo = Signal::derive(move || {
        plan_state.with(|p| p.as_ref().is_some_and(|p| !p.traced.is_empty()))
    });
    let traced = Signal::derive(move || {
        plan_state.with(|p| p.as_ref().map(|p| p.traced.clone()).unwrap_or_default())
    });
    // The toolbars live outside the reactive body so their inputs keep the
    // typed text when the screen reloads or an error appears.
    let toolbar = move || {
        view! {
            <ProjectToolbar
                available=true
                path=path
                active_path=active.into()
                error=toolbar_error.into()
                busy=busy.into()
                on_action=on_action
            />
            <PlanToolbar path=dxf_path open=plan_open can_undo=can_undo busy=busy.into()
                error=plan_error.into() on_open_dxf=on_open_dxf on_demo=on_demo
                on_undo=on_undo on_close=on_close />
        }
        .into_any()
    };
    view! {
        {move || match (plan_state.get(), state.get()) {
            (Some(st), _) => {
                let last = st.traced.last().map(|t| t.route_id.clone()).unwrap_or_default();
                let view_plan = view! {
                    <PlanView plan=st.plan.clone() picks=picks tracing=tracing traced=traced
                        route_layers=st.route_layers.clone() error=plan_error.into() on_finish=on_finish />
                }
                .into_any();
                let inventory = view! { <PlanInventory plan=st.plan.clone() /> }.into_any();
                match loaded_from_snapshot(st.snapshot) {
                    Ok(l) => view! {
                        <AppView entries=l.entries synthetic=st.synthetic || l.synthetic error=None summary=l.summary
                            project=st.plan.file_name.clone() toolbar=toolbar() plan=view_plan
                            inventory=inventory initial_selected=last />
                    }
                    .into_any(),
                    Err(e) => view! {
                        <AppView entries=Vec::new() synthetic=st.synthetic error=Some(e) toolbar=toolbar()
                            plan=view_plan inventory=inventory />
                    }
                    .into_any(),
                }
            }
            (None, None) => view! { <p class="muted" role="status">"Chargement des c\u{e2}bles..."</p> }.into_any(),
            (None, Some(Ok(l))) => view! {
                <AppView entries=l.entries synthetic=l.synthetic error=None summary=l.summary
                    project=active.get_untracked().unwrap_or_default() toolbar=toolbar() />
            }
            .into_any(),
            (None, Some(Err(e))) => view! { <AppView entries=Vec::new() synthetic=false error=Some(e) toolbar=toolbar() /> }
                .into_any(),
        }}
    }
}

/// Neither `demo` nor `tauri`: there is no data source, so say so.
#[cfg(not(any(feature = "demo", feature = "tauri")))]
#[component]
pub fn App() -> impl IntoView {
    view! { <AppView entries=Vec::new() synthetic=false error=Some("Aucune source de donn\u{e9}es compil\u{e9}e (activer la fonctionnalit\u{e9} `demo` ou `tauri`).".to_string()) /> }
}
