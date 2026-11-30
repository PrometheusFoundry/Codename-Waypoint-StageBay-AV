//! Project totals (stat strip, status donut) and the takeoff dock.

use crate::components::*;
use crate::format::{UnitMode, format_length};
use crate::icons;
use crate::workspace_state::TakeoffFilter;
use cablepath_app_dto::{ContributionSourceDto, ExportResultDto, TakeoffSummaryDto};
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

/// Column the takeoff is sorted on (display order only; the core's list
/// order is the default).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortKey {
    Id,
    CableType,
    From,
    To,
    Measured,
    Total,
}

impl SortKey {
    fn attr(self) -> &'static str {
        match self {
            SortKey::Id => "id",
            SortKey::CableType => "cable-type",
            SortKey::From => "from",
            SortKey::To => "to",
            SortKey::Measured => "measured",
            SortKey::Total => "total",
        }
    }
}

/// Text order with digit runs compared as numbers ("C-2" before "C-10"),
/// case-insensitive.
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let mut na = String::new();
                while let Some(c) = x.peek().copied().filter(char::is_ascii_digit) {
                    na.push(c);
                    x.next();
                }
                let mut nb = String::new();
                while let Some(d) = y.peek().copied().filter(char::is_ascii_digit) {
                    nb.push(d);
                    y.next();
                }
                let (ta, tb) = (na.trim_start_matches('0'), nb.trim_start_matches('0'));
                let o = ta.len().cmp(&tb.len()).then_with(|| ta.cmp(tb));
                if o != Ordering::Equal {
                    return o;
                }
            }
            (Some(c), Some(d)) => {
                if c != d {
                    return c.cmp(&d);
                }
                x.next();
                y.next();
            }
        }
    }
}

/// Sort takeoff rows for display. Lines without a value (no type, no
/// endpoint, not measured, unresolved total) always go last, in either
/// direction; ties keep the core's order (stable sort). Lengths compare as
/// the core's integer micrometres.
pub fn sort_entries(entries: &mut [RouteEntry], key: SortKey, descending: bool) {
    use std::cmp::Ordering;
    fn text(e: &RouteEntry, key: SortKey) -> Option<String> {
        match key {
            SortKey::Id => Some(e.route_id.clone()),
            SortKey::CableType => e.cable_type.clone(),
            SortKey::From => e.from.clone(),
            SortKey::To => e.to.clone(),
            _ => None,
        }
    }
    fn length(e: &RouteEntry, key: SortKey) -> Option<i64> {
        if !e.traced {
            return None;
        }
        match key {
            SortKey::Measured => measured_shown(&e.result),
            SortKey::Total => e
                .result
                .required_length_um
                .filter(|_| shows_resolved(&e.result)),
            _ => None,
        }
    }
    entries.sort_by(|a, b| {
        let o = match key {
            SortKey::Measured | SortKey::Total => match (length(a, key), length(b, key)) {
                (Some(x), Some(y)) => x.cmp(&y),
                (Some(_), None) => return Ordering::Less,
                (None, Some(_)) => return Ordering::Greater,
                (None, None) => Ordering::Equal,
            },
            _ => match (text(a, key), text(b, key)) {
                (Some(x), Some(y)) => natural_cmp(&x, &y),
                (Some(_), None) => return Ordering::Less,
                (None, Some(_)) => return Ordering::Greater,
                (None, None) => Ordering::Equal,
            },
        };
        if descending { o.reverse() } else { o }
    });
}

fn haystack(e: &RouteEntry) -> String {
    format!(
        "{} {} {} {} {}",
        e.route_id,
        e.label,
        e.from.clone().unwrap_or_default(),
        e.to.clone().unwrap_or_default(),
        e.cable_type.clone().unwrap_or_default()
    )
    .to_lowercase()
}

/// Ids of the rows shown under the filter and the search text, in order.
pub fn visible_ids(entries: &[RouteEntry], filter: TakeoffFilter, query: &str) -> Vec<String> {
    entries
        .iter()
        .filter(|e| row_visible(filter, query, shows_resolved(&e.result), &haystack(e)))
        .map(|e| e.route_id.clone())
        .collect()
}

/// One row of the takeoff table.
fn takeoff_row(
    e: RouteEntry,
    units: Signal<UnitMode>,
    on_select: Callback<String>,
    selected: Option<Signal<Option<String>>>,
    filter: Option<Signal<TakeoffFilter>>,
    query: Option<Signal<String>>,
    selection: Option<RwSignal<Vec<String>>>,
) -> impl IntoView {
    let id = e.route_id.clone();
    let id_sel = e.route_id.clone();
    let ok = shows_resolved(&e.result);
    let haystack = haystack(&e);
    let measured = measured_shown(&e.result);
    let required = e.result.required_length_um;
    // Joined runs list every cable: "100' 0\" + 50' 0\"".
    let stock: Vec<i64> = if ok {
        e.result.stock.pieces_um()
    } else {
        Vec::new()
    };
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
    let is_sel =
        move || selected.is_some_and(|s| s.with(|v| v.as_deref() == Some(id_sel.as_str())));
    let hidden = move || {
        let f = filter.map(|f| f.get()).unwrap_or_default();
        let q = query.map(|q| q.get()).unwrap_or_default();
        !row_visible(f, &q, ok, &haystack)
    };
    let click_id = id.clone();
    let tick_id = id.clone();
    let checked_id = id.clone();
    let checked_id2 = checked_id.clone();
    let ticked = move || selection.is_some_and(|s| s.with(|v| v.contains(&checked_id)));
    let ticked_row = move || selection.is_some_and(|s| s.with(|v| v.contains(&checked_id2)));
    let tick = move |ev: leptos::ev::Event| {
        if let Some(s) = selection {
            let on = event_target_checked(&ev);
            s.update(|v| {
                v.retain(|x| x != &tick_id);
                if on {
                    v.push(tick_id.clone());
                }
            });
        }
    };
    let cable_type = e.cable_type.clone().unwrap_or_else(dash);
    let cable_title = match (&e.cable_type, &e.connector) {
        (Some(t), Some(c)) => format!("{t} \u{b7} connecteur {c}"),
        (Some(t), None) => t.clone(),
        _ => "Type de c\u{e2}ble : non choisi (catalogue par d\u{e9}faut)".to_string(),
    };
    let notes_text = if e.notes.is_empty() {
        dash()
    } else {
        e.notes.clone()
    };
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
    let label = format!("S\u{e9}lectionner {}", e.route_id);
    view! {
        <tr class:sel=is_sel class:hidden=hidden class:ticked=ticked_row data-route-row=e.route_id.clone()
            on:click=move |_| on_select.run(id.clone())>
            <td class="chk" on:click=|ev| ev.stop_propagation()>
                <input type="checkbox" disabled=selection.is_none() aria-label=label data-testid="tk-row-check"
                    prop:checked=ticked on:change=tick />
            </td>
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
}

/// The per-cable bordereau table: core values only. Used by the panel and
/// the Takeoff section, so they always agree. Every length follows the
/// selected unit; the stock column uses the compact one-system form. A click
/// on a sortable header sorts the rows for display (again: reverse, a third
/// time: back to the core's order). With `selection`, rows can be ticked.
#[component]
pub fn TakeoffTable(
    entries: Vec<RouteEntry>,
    units: Signal<UnitMode>,
    on_select: Callback<String>,
    #[prop(optional)] selected: Option<Signal<Option<String>>>,
    #[prop(optional)] filter: Option<Signal<TakeoffFilter>>,
    #[prop(optional)] query: Option<Signal<String>>,
    /// Ticked cables (multi-selection); absent: the boxes stay disabled.
    #[prop(optional)]
    selection: Option<RwSignal<Vec<String>>>,
) -> impl IntoView {
    let sort: RwSignal<Option<(SortKey, bool)>> = RwSignal::new(None);
    let entries = StoredValue::new(entries);
    let rows = move || {
        let mut v = entries.get_value();
        if let Some((k, desc)) = sort.get() {
            sort_entries(&mut v, k, desc);
        }
        v.into_iter()
            .map(|e| takeoff_row(e, units, on_select, selected, filter, query, selection))
            .collect_view()
    };
    let head = move |text: &'static str, key: SortKey, num: bool| {
        let aria = move || match sort.get() {
            Some((k, false)) if k == key => "ascending",
            Some((k, true)) if k == key => "descending",
            _ => "none",
        };
        let arrow = move || match sort.get() {
            Some((k, false)) if k == key => " \u{25b2}",
            Some((k, true)) if k == key => " \u{25bc}",
            _ => "",
        };
        let click = move |_| {
            sort.update(|s| {
                *s = match *s {
                    Some((k, false)) if k == key => Some((key, true)),
                    Some((k, true)) if k == key => None,
                    _ => Some((key, false)),
                }
            })
        };
        view! {
            <th class:num=num aria-sort=aria>
                <button type="button" class="th-sort" data-sort=key.attr() on:click=click
                    title="Trier (encore : inverser, puis ordre de la liste)">{text}{arrow}</button>
            </th>
        }
    };
    // Header box: ticks every row shown (filter and search), or clears them.
    let all_shown = move || {
        let f = filter.map(|f| f.get()).unwrap_or_default();
        let q = query.map(|q| q.get()).unwrap_or_default();
        entries.with_value(|v| visible_ids(v, f, &q))
    };
    let all_ticked = move || {
        let shown = all_shown();
        !shown.is_empty()
            && selection.is_some_and(|s| s.with(|v| shown.iter().all(|id| v.contains(id))))
    };
    let tick_all = move |ev: leptos::ev::Event| {
        if let Some(s) = selection {
            let shown = all_shown();
            let on = event_target_checked(&ev);
            s.update(|v| {
                v.retain(|x| !shown.contains(x));
                if on {
                    v.extend(shown);
                }
            });
        }
    };
    view! {
        <table class="table takeoff-table">
            <thead><tr>
                <th class="chk"><input type="checkbox" disabled=selection.is_none() aria-label="Tout s\u{e9}lectionner (lignes affich\u{e9}es)"
                    data-testid="tk-check-all" prop:checked=all_ticked on:change=tick_all /></th>
                {head("#", SortKey::Id, false)}
                {head("Type de c\u{e2}ble", SortKey::CableType, false)}
                {head("De", SortKey::From, false)}
                {head("\u{c0}", SortKey::To, false)}
                {head("Longueur mesur\u{e9}e", SortKey::Measured, true)}
                <th class="num">"R\u{e8}gles"</th>
                {head("Longueur totale", SortKey::Total, true)}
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
        .map(|e| (haystack(e), shows_resolved(&e.result)))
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

/// Takeoff bulk actions of an open project (spec §10). `Copy`.
#[derive(Clone, Copy)]
pub struct TakeoffCtl {
    pub busy: Signal<bool>,
    /// Last refusal of a bulk action.
    pub error: RwSignal<Option<String>>,
    /// Last export of the selection.
    pub exported: RwSignal<Option<Result<ExportResultDto, String>>>,
    /// (cable ids, type or `None` to clear): one save, all or nothing.
    pub on_assign: Callback<(Vec<String>, Option<String>)>,
    /// (`"csv"`, `"xlsx"` or `"pdf"`, cable ids in list order).
    pub on_export: Callback<(&'static str, Vec<String>)>,
}

impl TakeoffCtl {
    /// Handles that do nothing (tests and the build without a backend).
    pub fn inert() -> Self {
        TakeoffCtl {
            busy: Signal::stored(false),
            error: RwSignal::new(None),
            exported: RwSignal::new(None),
            on_assign: Callback::new(|_: (Vec<String>, Option<String>)| {}),
            on_export: Callback::new(|_: (&'static str, Vec<String>)| {}),
        }
    }
}

/// Value of the "remove the type" choice in the bulk select.
const CLEAR_TYPE: &str = "\u{1f}aucun";

/// The bulk bar above the takeoff: how many cables are ticked, assign one
/// cable type to all of them (traced cables only; the core refuses the rest
/// and changes nothing), export just them, or clear the selection.
#[component]
pub fn BulkBar(
    entries: Vec<RouteEntry>,
    selection: RwSignal<Vec<String>>,
    ctl: TakeoffCtl,
    /// Type names offered: library types first, then inventory families.
    types: Vec<String>,
) -> impl IntoView {
    let order: Vec<(String, bool)> = entries
        .iter()
        .map(|e| (e.route_id.clone(), e.traced))
        .collect();
    let order = StoredValue::new(order);
    // Ticked ids that are in the current list, in list order.
    let picked = move || {
        let sel = selection.get();
        order.with_value(|o| {
            o.iter()
                .filter(|(id, _)| sel.contains(id))
                .cloned()
                .collect::<Vec<_>>()
        })
    };
    let count = move || picked().len();
    let untraced = move || {
        picked()
            .into_iter()
            .filter(|(_, t)| !t)
            .map(|(id, _)| id)
            .collect::<Vec<_>>()
    };
    let ids = move || picked().into_iter().map(|(id, _)| id).collect::<Vec<_>>();
    let choice = RwSignal::new(String::new());
    let has_types = !types.is_empty();
    let options = types
        .into_iter()
        .map(|t| view! { <option value=t.clone()>{t.clone()}</option> })
        .collect_view();
    let assign = move |_| {
        let c = choice.get_untracked();
        let family = (c != CLEAR_TYPE).then_some(c);
        ctl.on_assign.run((ids(), family));
    };
    let blocked = move || {
        ctl.busy.get() || count() == 0 || choice.with(String::is_empty) || !untraced().is_empty()
    };
    let export_button = move |format: &'static str, text: &'static str| {
        view! {
            <button type="button" class="btn" data-testid=format!("tk-export-sel-{format}")
                disabled=move || ctl.busy.get() || count() == 0
                on:click=move |_| ctl.on_export.run((format, ids()))>{text}</button>
        }
    };
    let exported = move || {
        ctl.exported.get().map(|r| match r {
            Ok(x) => view! {
                <p class="chip ok" role="status" data-testid="tk-export-sel-done">
                    {format!("{} c\u{e2}ble(s) export\u{e9}(s) \u{b7} {} non r\u{e9}solu(s) : {}", x.route_count, x.unresolved_count, x.path)}
                </p>
            }.into_any(),
            Err(e) => view! { <p class="chip warn" role="alert" data-testid="tk-bulk-error">{e}</p> }.into_any(),
        })
    };
    view! {
        <section class="bulk-bar" aria-label="Actions sur la s\u{e9}lection" data-testid="tk-bulk">
            <div class="bulk-row">
                <strong data-testid="tk-selected-count">{move || match count() {
                    0 => "Aucun c\u{e2}ble s\u{e9}lectionn\u{e9}".to_string(),
                    1 => "1 c\u{e2}ble s\u{e9}lectionn\u{e9}".to_string(),
                    n => format!("{n} c\u{e2}bles s\u{e9}lectionn\u{e9}s"),
                }}</strong>
                <button type="button" class="btn" data-testid="tk-clear"
                    disabled=move || count() == 0 on:click=move |_| selection.set(Vec::new())>"D\u{e9}s\u{e9}lectionner"</button>
                <span class="sep" aria-hidden="true"></span>
                <label class="bulk-field">
                    <span>"Type de c\u{e2}ble"</span>
                    <select data-testid="tk-bulk-type" aria-label="Type de c\u{e2}ble \u{e0} attribuer"
                        disabled=move || !has_types || ctl.busy.get()
                        prop:value=move || choice.get()
                        on:change=move |ev| choice.set(event_target_value(&ev))>
                        <option value="">{if has_types { "\u{2014} choisir \u{2014}" } else { "aucun type (biblioth\u{e8}que ou inventaire)" }}</option>
                        <option value=CLEAR_TYPE>"Retirer le type"</option>
                        {options}
                    </select>
                </label>
                <button type="button" class="btn primary" data-testid="tk-bulk-assign"
                    disabled=blocked on:click=assign>"Attribuer \u{e0} la s\u{e9}lection"</button>
                <span class="sep" aria-hidden="true"></span>
                <span class="eyebrow">"Exporter la s\u{e9}lection"</span>
                {export_button("csv", "CSV")}
                {export_button("xlsx", "Excel")}
                {export_button("pdf", "PDF")}
            </div>
            {move || {
                let u = untraced();
                (!u.is_empty()).then(|| view! {
                    <p class="chip warn" role="note" data-testid="tk-bulk-untraced">
                        {format!("Non trac\u{e9}(s) dans la s\u{e9}lection : {}. Le type s'attribue aux parcours trac\u{e9}s seulement : tracez-les ou retirez-les de la s\u{e9}lection.", u.join(", "))}
                    </p>
                })
            }}
            {move || ctl.error.get().map(|e| view! { <p class="chip warn" role="alert" data-testid="tk-bulk-error">{e}</p> })}
            {exported}
        </section>
    }
}
