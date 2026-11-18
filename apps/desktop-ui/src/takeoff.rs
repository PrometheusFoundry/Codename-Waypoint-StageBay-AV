//! Project totals (stat strip, status donut) and the takeoff dock.

use crate::components::*;
use crate::format::{UnitMode, format_length};
use crate::icons;
use cablepath_app_dto::{StockSelectionDto, TakeoffSummaryDto};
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

/// Smallest and largest-fraction bounds of the dock's table height.
pub const DOCK_MIN_PX: f64 = 120.0;
const DOCK_MAX_FRACTION: f64 = 0.6;

/// Clamps a dragged dock height to 120 px .. 60 % of the viewport height
/// (display geometry only).
pub fn clamp_dock_height(height: f64, viewport_height: f64) -> f64 {
    let max = (viewport_height * DOCK_MAX_FRACTION).max(DOCK_MIN_PX);
    height.clamp(DOCK_MIN_PX, max)
}

/// The per-cable bordereau table: core values only. Used by the dock, the
/// Takeoff section and the report preview, so they always agree.
#[component]
pub fn TakeoffTable(
    summary: Option<TakeoffSummaryDto>,
    entries: Vec<RouteEntry>,
    units: Signal<UnitMode>,
    on_select: Callback<String>,
    #[prop(optional)] selected: Option<Signal<Option<String>>>,
) -> impl IntoView {
    let margins = summary.map(|s| s.margins).unwrap_or_default();
    let rows = entries
        .into_iter()
        .map(|e| {
            let id = e.route_id.clone();
            let id_sel = e.route_id.clone();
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
            let is_sel = move || {
                selected.is_some_and(|s| s.with(|v| v.as_deref() == Some(id_sel.as_str())))
            };
            let click_id = id.clone();
            view! {
                <tr class:sel=is_sel on:click=move |_| on_select.run(id.clone())>
                    <td class="mono">
                        <button type="button" class="linklike" on:click=move |ev| { ev.stop_propagation(); on_select.run(click_id.clone()); }>{e.route_id.clone()}</button>
                    </td>
                    <td>{e.label.clone()}</td>
                    <td class="mono num">{move || match (ok, required) { (true, Some(v)) => format_length(v, units.get()), _ => UNRESOLVED.to_string() }}</td>
                    <td class="mono num">{move || stock.map(|v| format_length(v, units.get().compact())).unwrap_or_else(|| "\u{2014}".into())}</td>
                    <td class="mono num">{move || margin.filter(|_| ok).map(|m| format!("+{}", format_length(m, units.get().compact()))).unwrap_or_else(|| "\u{2014}".into())}</td>
                    <td>{if ok { view! { <span class="chip ok">"R\u{e9}solu"</span> }.into_any() } else { unresolved_badge().into_any() }}</td>
                </tr>
            }
        })
        .collect_view();
    view! {
        <table class="table">
            <thead><tr><th>"C\u{e2}ble"</th><th>"Libell\u{e9}"</th><th class="num">"Requis"</th><th class="num">"Touret"</th><th class="num">"Marge"</th><th>"Statut"</th></tr></thead>
            <tbody>{rows}</tbody>
        </table>
    }
    .into_any()
}

/// Bottom takeoff dock: per-cable bordereau and exports. Collapsible, and
/// resizable by dragging its top edge (pointer events) or with the arrow keys
/// on the handle; the height is applied through CSSOM.
#[component]
pub fn TakeoffDrawer(
    summary: Option<TakeoffSummaryDto>,
    entries: Vec<RouteEntry>,
    units: Signal<UnitMode>,
    open: RwSignal<bool>,
    on_select: Callback<String>,
    #[prop(optional)] selected: Option<Signal<Option<String>>>,
    /// Dock height in px (kept by the caller across rebuilds).
    #[prop(optional)]
    height: Option<RwSignal<f64>>,
) -> impl IntoView {
    let height = height.unwrap_or_else(|| RwSignal::new(220.0_f64));
    // (pointer y, dock height) when the drag started.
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
    view! {
        <footer class="drawer" class:open=move || open.get() aria-label="Tiroir takeoff">
            <div
                class="dock-handle"
                class:hidden=move || !open.get()
                role="separator"
                aria-orientation="horizontal"
                aria-label="Redimensionner le tiroir takeoff"
                tabindex="0"
                data-testid="dock-handle"
                on:pointerdown=move |ev| {
                    ev.prevent_default();
                    drag.set(Some((f64::from(ev.client_y()), height.get_untracked())));
                }
                on:keydown=on_key
            ></div>
            <div class="drawer-bar">
                <button type="button" class="drawer-toggle" aria-expanded=move || if open.get() { "true" } else { "false" } on:click=move |_| open.update(|o| *o = !*o)>
                    {move || if open.get() { icons::chevron_down().into_any() } else { icons::chevron_up().into_any() }}
                    "Tiroir takeoff"
                </button>
                <span class="spacer"></span>
                <span class="eyebrow">"Exports"</span>
                <button type="button" class="export" disabled=true title="Pas encore construit (M5)">"XLSX"</button>
                <button type="button" class="export" disabled=true title="Pas encore construit (M5)">"PDF A1"</button>
                <button type="button" class="export" disabled=true title="Pas encore construit (M5)">"CSV \u{e9}tiquettes"</button>
            </div>
            <div class="drawer-body" data-testid="takeoff-table">
                <div class="drawer-clip"><div class="drawer-scroll" style:height=move || format!("{:.0}px", height.get())>
                    <TakeoffTable summary=summary entries=entries units=units on_select=on_select selected=selected.unwrap_or_else(|| Signal::stored(None)) />
                </div></div>
            </div>
        </footer>
    }
    .into_any()
}
