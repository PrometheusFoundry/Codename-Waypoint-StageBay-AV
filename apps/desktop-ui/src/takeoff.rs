//! Project totals (stat strip, status donut) and the takeoff dock.

use crate::components::*;
use crate::format::{UnitMode, format_length};
use crate::icons;
use crate::workspace_state::TakeoffFilter;
use cablepath_app_dto::{ContributionSourceDto, TakeoffSummaryDto};
use leptos::prelude::*;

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
    let lines = s.stock.clone();
    let stock = move || {
        if lines.is_empty() {
            return "\u{2014}".to_string();
        }
        let mode = units.get().compact();
        lines
            .iter()
            .map(|l| {
                format!(
                    "{} \u{d7} {} ({})",
                    l.count,
                    format_length(l.length_um, mode),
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

/// Smallest and largest-fraction bounds of the takeoff table's height.
pub const DOCK_MIN_PX: f64 = 160.0;
const DOCK_MAX_FRACTION: f64 = 0.6;

/// Clamps a dragged table height to 160 px .. 60 % of the viewport height
/// (display geometry only).
pub fn clamp_dock_height(height: f64, viewport_height: f64) -> f64 {
    let max = (viewport_height * DOCK_MAX_FRACTION).max(DOCK_MIN_PX);
    height.clamp(DOCK_MIN_PX, max)
}

/// Whether a takeoff row shows under the filter and the search text (display
/// only). `haystack` is the lower-case text searched.
pub fn row_visible(filter: TakeoffFilter, query: &str, resolved: bool, haystack: &str) -> bool {
    let q = query.trim().to_lowercase();
    filter.matches(resolved) && (q.is_empty() || haystack.contains(&q))
}

fn dash() -> String {
    "\u{2014}".to_string()
}

/// The per-cable bordereau table: core values only. Used by the panel and
/// the Takeoff section, so they always agree. Every length follows the
/// selected unit; the stock column uses the compact one-system form.
#[component]
pub fn TakeoffTable(
    entries: Vec<RouteEntry>,
    units: Signal<UnitMode>,
    on_select: Callback<String>,
    #[prop(optional)] selected: Option<Signal<Option<String>>>,
    #[prop(optional)] filter: Option<Signal<TakeoffFilter>>,
    #[prop(optional)] query: Option<Signal<String>>,
) -> impl IntoView {
    let rows = entries
        .into_iter()
        .map(|e| {
            let id = e.route_id.clone();
            let id_sel = e.route_id.clone();
            let ok = shows_resolved(&e.result);
            let haystack = format!(
                "{} {} {} {}",
                e.route_id,
                e.label,
                e.from.clone().unwrap_or_default(),
                e.to.clone().unwrap_or_default()
            )
            .to_lowercase();
            let measured = measured_shown(&e.result);
            let required = e.result.required_length_um;
            // Joined runs list every cable: "100' 0\" + 50' 0\"".
            let stock: Vec<i64> = if ok { e.result.stock.pieces_um() } else { Vec::new() };
            let rules: Vec<(String, i64)> = e
                .result
                .contributions
                .iter()
                .filter(|c| matches!(c.source, ContributionSourceDto::Rule { .. }))
                .map(|c| (c.label.clone(), c.length_um))
                .collect();
            let rules_title = rules
                .iter()
                .map(|(l, _)| l.as_str())
                .collect::<Vec<_>>()
                .join(" \u{b7} ");
            let is_sel = move || {
                selected.is_some_and(|s| s.with(|v| v.as_deref() == Some(id_sel.as_str())))
            };
            let hidden = move || {
                let f = filter.map(|f| f.get()).unwrap_or_default();
                let q = query.map(|q| q.get()).unwrap_or_default();
                !row_visible(f, &q, ok, &haystack)
            };
            let click_id = id.clone();
            let cable_type = e.cable_type.clone().unwrap_or_else(dash);
            let cable_title = match (&e.cable_type, &e.connector) {
                (Some(t), Some(c)) => format!("{t} \u{b7} connecteur {c}"),
                (Some(t), None) => t.clone(),
                _ => "Type de c\u{e2}ble : non choisi (catalogue par d\u{e9}faut)".to_string(),
            };
            let notes_text = if e.notes.is_empty() { dash() } else { e.notes.clone() };
            let notes_title = e.notes.clone();
            let from = e.from.clone().unwrap_or_else(dash);
            let to = e.to.clone().unwrap_or_else(dash);
            let state = untraced_state(&e);
            let len = move |um: Option<i64>| match (state, ok, um) {
                (Some(s), _, _) => s.to_string(),
                (None, true, Some(v)) => format_length(v, units.get()),
                _ => UNRESOLVED.to_string(),
            };
            // The measured path shows once the geometry is measured, even while
            // the total is unresolved (no cable type yet).
            let measured_len = move |um: Option<i64>| match (state, um) {
                (Some(s), _) => s.to_string(),
                (None, Some(v)) => format_length(v, units.get()),
                _ => UNRESOLVED.to_string(),
            };
            let measured_class = match (state, measured) {
                (Some(_), _) => "mono num muted",
                (None, Some(_)) => "mono num",
                _ => "mono num unresolved",
            };
            let num_class = if state.is_some() {
                "mono num muted"
            } else if ok {
                "mono num"
            } else {
                "mono num unresolved"
            };
            let sheet_length = e.sheet_length.clone().unwrap_or_else(dash);
            view! {
                <tr class:sel=is_sel class:hidden=hidden data-route-row=e.route_id.clone()
                    on:click=move |_| on_select.run(id.clone())>
                    <td class="chk"><input type="checkbox" disabled=true aria-label="S\u{e9}lectionner la ligne" /></td>
                    <td class="mono">
                        <button type="button" class="linklike" on:click=move |ev| { ev.stop_propagation(); on_select.run(click_id.clone()); }>{e.route_id.clone()}</button>
                    </td>
                    <td class="mono" data-col="cable-type" title=cable_title>{cable_type}</td>
                    <td class="mono" data-col="from">{from}</td>
                    <td class="mono" data-col="to">{to}</td>
                    <td class=measured_class data-col="measured">{move || measured_len(measured)}</td>
                    <td class="mono num" data-col="rules" title=rules_title>
                        {move || if rules.is_empty() {
                            dash()
                        } else {
                            rules.iter().map(|(_, l)| format_length(*l, units.get().compact())).collect::<Vec<_>>().join(" \u{b7} ")
                        }}
                    </td>
                    <td class=num_class data-col="total">{move || len(required)}</td>
                    <td class="mono num" data-col="stock">{move || if stock.is_empty() {
                        dash()
                    } else {
                        stock.iter().map(|v| format_length(*v, units.get().compact())).collect::<Vec<_>>().join(" + ")
                    }}</td>
                    <td class="mono num muted" data-col="sheet-length">{sheet_length}</td>
                    <td class="muted" data-col="notes" title=notes_title>{notes_text}</td>
                </tr>
            }
        })
        .collect_view();
    view! {
        <table class="table takeoff-table">
            <thead><tr>
                <th class="chk"><input type="checkbox" disabled=true aria-label="Tout s\u{e9}lectionner" /></th>
                <th>"#"</th>
                <th>"Type de c\u{e2}ble"</th>
                <th>"De"</th>
                <th>"\u{c0}"</th>
                <th class="num">"Longueur mesur\u{e9}e"</th>
                <th class="num">"R\u{e8}gles"</th>
                <th class="num">"Longueur totale"</th>
                <th class="num">"Touret"</th>
                <th class="num" title="Texte de la feuille de tirage : preuve seulement, jamais utilis\u{e9} dans un calcul">"Longueur feuille"</th>
                <th>"Notes"</th>
            </tr></thead>
            <tbody>{rows}</tbody>
        </table>
    }
    .into_any()
}

/// "Takeoff câbles" panel under the canvas: always visible, collapsible, and
/// resizable by dragging its top edge (pointer events) or with the arrow keys
/// on the handle; the height is applied through CSSOM.
#[component]
pub fn TakeoffPanel(
    summary: Option<TakeoffSummaryDto>,
    entries: Vec<RouteEntry>,
    units: Signal<UnitMode>,
    open: RwSignal<bool>,
    on_select: Callback<String>,
    #[prop(optional)] selected: Option<Signal<Option<String>>>,
    /// Table height in px (kept by the caller across rebuilds).
    #[prop(optional)]
    height: Option<RwSignal<f64>>,
    filter: RwSignal<TakeoffFilter>,
    search: RwSignal<String>,
    search_ref: NodeRef<leptos::html::Input>,
    /// Opens the export card (absent: the button stays disabled).
    #[prop(default = None)]
    on_export: Option<Callback<()>>,
) -> impl IntoView {
    let height = height.unwrap_or_else(|| RwSignal::new(180.0_f64));
    // (pointer y, table height) when the drag started.
    let drag: RwSignal<Option<(f64, f64)>> = RwSignal::new(None);
    let viewport = move || {
        leptos::prelude::window()
            .inner_height()
            .ok()
            .and_then(|v| v.as_f64())
            .unwrap_or(960.0)
    };
    #[cfg(target_arch = "wasm32")]
    {
        let mv = window_event_listener(leptos::ev::pointermove, move |ev| {
            if let Some((y0, h0)) = drag.get_untracked() {
                height.set(clamp_dock_height(
                    h0 + y0 - f64::from(ev.client_y()),
                    viewport(),
                ));
            }
        });
        let up = window_event_listener(leptos::ev::pointerup, move |_| drag.set(None));
        on_cleanup(move || {
            mv.remove();
            up.remove();
        });
    }
    let on_key = move |ev: leptos::ev::KeyboardEvent| {
        let delta = match ev.key().as_str() {
            "ArrowUp" => 24.0,
            "ArrowDown" => -24.0,
            _ => return,
        };
        ev.prevent_default();
        height.update(|h| *h = clamp_dock_height(*h + delta, viewport()));
    };
    // Rows shown (a count, not a length) and the core total of resolved routes.
    let meta: Vec<(String, bool)> = entries
        .iter()
        .map(|e| {
            (
                format!(
                    "{} {} {} {}",
                    e.route_id,
                    e.label,
                    e.from.clone().unwrap_or_default(),
                    e.to.clone().unwrap_or_default()
                )
                .to_lowercase(),
                shows_resolved(&e.result),
            )
        })
        .collect();
    let shown = move || {
        let (f, q) = (filter.get(), search.get());
        meta.iter()
            .filter(|(h, ok)| row_visible(f, &q, *ok, h))
            .count()
    };
    let total = move || match summary.as_ref() {
        None => dash(),
        Some(s) => match (s.resolved_count, s.total_required_resolved_um) {
            (0, _) => dash(),
            (_, Some(t)) => format_length(t, units.get()),
            (_, None) => "D\u{c9}PASSEMENT 2^53 \u{b5}m".to_string(),
        },
    };
    let filter_button = move |f: TakeoffFilter, text: &'static str| {
        view! {
            <button type="button" aria-pressed=move || (filter.get() == f).to_string()
                on:click=move |_| filter.set(f)>{text}</button>
        }
    };
    view! {
        <section class="takeoff" class:open=move || open.get() aria-label="Takeoff c\u{e2}bles" data-testid="takeoff-panel">
            <div
                class="dock-handle"
                class:hidden=move || !open.get()
                role="separator"
                aria-orientation="horizontal"
                aria-label="Redimensionner le panneau takeoff"
                tabindex="0"
                data-testid="dock-handle"
                on:pointerdown=move |ev| {
                    ev.prevent_default();
                    drag.set(Some((f64::from(ev.client_y()), height.get_untracked())));
                }
                on:keydown=on_key
            ></div>
            <header class="tk-head">
                <h2>{icons::table()}"Takeoff c\u{e2}bles"</h2>
                <label class="search">
                    {icons::search()}
                    <input type="search" class="mono" node_ref=search_ref aria-label="Rechercher un c\u{e2}ble"
                        placeholder="ID, De, \u{c0} ou libell\u{e9} (Ctrl+K)"
                        prop:value=move || search.get()
                        on:input=move |ev| search.set(event_target_value(&ev)) />
                </label>
                <div class="seg-control" role="group" aria-label="Filtre" data-testid="takeoff-filter">
                    <span class="eyebrow">{icons::filter()}"Filtre"</span>
                    {filter_button(TakeoffFilter::All, "Tous")}
                    {filter_button(TakeoffFilter::Resolved, "R\u{e9}solus")}
                    {filter_button(TakeoffFilter::Unresolved, "Non r\u{e9}solus")}
                </div>
                <span class="spacer"></span>
                <button type="button" class="btn" disabled=on_export.is_none() data-testid="takeoff-export"
                    title=if on_export.is_some() { "Exporter : CSV, Excel ou PDF (section Rapports)" } else { "Exports : \u{e0} venir (M3)" }
                    on:click=move |_| if let Some(cb) = on_export { cb.run(()) }>"Exporter"{icons::chevron_down()}</button>
                <button type="button" class="btn icon-btn" data-testid="takeoff-collapse"
                    aria-expanded=move || if open.get() { "true" } else { "false" }
                    aria-label=move || if open.get() { "R\u{e9}duire le panneau takeoff" } else { "D\u{e9}velopper le panneau takeoff" }
                    on:click=move |_| open.update(|o| *o = !*o)>
                    {move || if open.get() { icons::chevron_down().into_any() } else { icons::chevron_up().into_any() }}
                </button>
            </header>
            <div class="drawer-body" data-testid="takeoff-table">
                <div class="drawer-clip">
                    <div class="tk-scroll" style:max-height=move || format!("{:.0}px", height.get())>
                        <TakeoffTable entries=entries units=units on_select=on_select
                            selected=selected.unwrap_or_else(|| Signal::stored(None))
                            filter=Signal::from(filter) query=Signal::from(search) />
                    </div>
                    <footer class="tk-foot" data-testid="takeoff-footer">
                        <span data-testid="footer-count">{move || match shown() { 1 => "1 c\u{e2}ble".to_string(), n => format!("{n} c\u{e2}bles") }}</span>
                        <span class="sep" aria-hidden="true">"|"</span>
                        <span title="Total du projet calcul\u{e9} par le moteur, ind\u{e9}pendant du filtre et de la recherche">"total projet "<span class="mono" data-testid="footer-total">{total}</span>" (r\u{e9}solus)"</span>
                    </footer>
                </div>
            </div>
        </section>
    }
    .into_any()
}

/// "Options d'export": all disabled until the exports exist (M3).
#[component]
pub fn ExportOptions() -> impl IntoView {
    let option = |label: &'static str| {
        view! { <label><input type="checkbox" disabled=true />{label}</label> }
    };
    view! {
        <aside class="export-card" aria-label="Options d'export" data-testid="export-options">
            <div class="ex-inner">
                <h2>{icons::download()}"Options d'export"</h2>
                <div class="ex-list">
                    {option("Takeoff CSV")}
                    {option("Rapport d\u{e9}taill\u{e9} PDF")}
                    {option("Annotations du plan PDF")}
                </div>
                <button type="button" class="btn primary" disabled=true title="Exports : \u{e0} venir (M3)">"Tout exporter"</button>
                <span class="chip concept mini">"M3 : exports \u{e0} venir"</span>
            </div>
        </aside>
    }
}
