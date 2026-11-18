//! CablePath AV Command Center (layout from Mubeen's "Waypoint Project
//! Dashboard" mock-up): title bar, toolbar, left panel (cables, CAD layers),
//! centre (route schematic, plan), right inspector (formula, physical/AV,
//! rules & audit) and the bottom takeoff drawer.
//!
//! The screen shows core values only. It never adds, subtracts or estimates a
//! length: totals and margins come from `cablepath_domain::summarize` through
//! the snapshot. Parts that are not built yet are labelled empty panels,
//! never sample numbers.

use cablepath_app_dto::{
    CalculationResultDto, RouteSummary, SeverityDto, StockSelectionDto, TakeoffSummaryDto,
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

pub(crate) fn unresolved_badge() -> impl IntoView {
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

pub use crate::app::App;
pub use crate::inspector::*;
pub use crate::shell::*;
pub use crate::takeoff::*;
