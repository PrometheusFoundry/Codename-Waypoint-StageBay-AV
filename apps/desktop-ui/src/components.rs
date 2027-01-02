//! StageBay Command Center (layout from Mubeen's "Waypoint Project
//! Dashboard" mock-up): title bar, toolbar, left panel (cables, CAD layers),
//! centre (route schematic, plan), right inspector (formula, physical/AV,
//! rules & audit) and the bottom takeoff drawer.
//!
//! The screen shows core values only. It never adds, subtracts or estimates a
//! length: totals and margins come from `cablepath_domain::summarize` through
//! the snapshot. Parts that are not built yet are labelled empty panels,
//! never sample numbers.

use crate::format::{UnitMode, format_length};
use crate::i18n::tr;
use cablepath_app_dto::{CalculationResultDto, RouteSummary, SeverityDto, TakeoffSummaryDto};
use leptos::prelude::*;

/// The drawing a cable was traced on, and whether it is the open one.
pub use cablepath_app_dto::RouteDrawingDto as DrawingRef;

/// One selectable route with the core result shown for it.
#[derive(Clone, Debug, PartialEq)]
pub struct RouteEntry {
    pub route_id: String,
    pub label: String,
    /// TAG of the first and last point, when the core knows them.
    pub from: Option<String>,
    pub to: Option<String>,
    /// Cable family chosen for the route and its connector (from the
    /// applied stock inventory), when set.
    pub cable_type: Option<String>,
    pub connector: Option<String>,
    /// Operator note on the cable line (empty when none).
    pub notes: String,
    /// False for a pull sheet line not traced yet or a saved route that could
    /// not be traced again: it has no length, whatever its result says.
    pub traced: bool,
    /// The pull sheet's own length text (evidence only, never calculated on).
    pub sheet_length: Option<String>,
    /// Its drawing, set only when the project has several.
    pub drawing: Option<DrawingRef>,
    pub result: CalculationResultDto,
}

/// False for a cable of a closed drawing (ADR-0011).
pub fn on_open_drawing(e: &RouteEntry) -> bool {
    e.drawing.as_ref().is_none_or(|d| d.open)
}

/// What the canvas overlays show for a route: core values only. The measured
/// path shows as soon as the geometry is measured ([`measured_shown`]); the
/// required length only while the whole result is shown as resolved.
#[derive(Clone, Debug, PartialEq)]
pub struct RouteBadge {
    pub route_id: String,
    pub measured_um: Option<i64>,
    /// The whole result is shown as resolved ([`shows_resolved`]).
    pub resolved: bool,
    pub required_um: Option<i64>,
    pub from: Option<String>,
    pub to: Option<String>,
}

/// Cables of a closed drawing get no badge: their path is not on the canvas.
pub fn badges_from(entries: &[RouteEntry]) -> Vec<RouteBadge> {
    entries
        .iter()
        .filter(|e| on_open_drawing(e))
        .map(|e| {
            let ok = shows_resolved(&e.result);
            RouteBadge {
                route_id: e.route_id.clone(),
                measured_um: measured_shown(&e.result),
                resolved: ok,
                required_um: e.result.required_length_um.filter(|_| ok),
                from: e.from.clone(),
                to: e.to.clone(),
            }
        })
        .collect()
}

/// The single rule for "may this result be shown as resolved": the core's
/// `resolved` flag AND every value it implies. Anything else (including
/// inconsistent input such as `resolved: true` with a null length) is shown as
/// unresolved.
pub fn shows_resolved(r: &CalculationResultDto) -> bool {
    r.resolved
        && r.required_length_um.is_some()
        && r.measured_path_um.is_some()
        && !r.stock.pieces_um().is_empty()
        && r.unresolved_segments.is_empty()
        && !r.findings.iter().any(|f| f.severity == SeverityDto::Error)
}

/// The measured path length, shown on its own as soon as the core measured
/// every segment, even while the result is unresolved for another reason
/// (no cable type or stock catalog, a blocking rule finding). It is pure
/// geometry from the drawing scale: never a guess, never the required length.
pub fn measured_shown(r: &CalculationResultDto) -> Option<i64> {
    r.measured_path_um
        .filter(|_| r.unresolved_segments.is_empty())
}

/// The sample-data banner shows when any route summary is flagged synthetic by
/// the backend (never inferred from a label).
pub fn any_synthetic(routes: &[RouteSummary]) -> bool {
    routes.iter().any(|r| r.synthetic)
}

/// Why a line has no length because it was never measured: `Some("non trac\u{e9}")`
/// for a pull sheet line, `Some("non restaur\u{e9}")` for a saved route that
/// could not be traced again, `None` for a traced route.
pub fn untraced_state(e: &RouteEntry) -> Option<&'static str> {
    if e.traced {
        return None;
    }
    if e.drawing.as_ref().is_some_and(|d| !d.open) {
        return Some("sur un autre plan");
    }
    let restored_failed = e
        .result
        .findings
        .first()
        .is_some_and(|f| f.code == "ROUTE_NOT_RESTORED");
    Some(if restored_failed {
        "non restaur\u{e9}"
    } else {
        "non trac\u{e9}"
    })
}

/// Shown wherever a length is not resolved.
pub const UNRESOLVED: &str = "NON R\u{c9}SOLU";

/// `UNRESOLVED` in the current language (the const is the French text).
pub fn unresolved() -> &'static str {
    tr("NON R\u{c9}SOLU")
}

/// An `untraced_state` text in the current language.
pub fn state_label(state: &str) -> &'static str {
    match state {
        "non restaur\u{e9}" => tr("non restaur\u{e9}"),
        "sur un autre plan" => tr("sur un autre plan"),
        _ => tr("non trac\u{e9}"),
    }
}

pub(crate) fn unresolved_badge() -> impl IntoView {
    view! { <span class="chip bad">{unresolved()}</span> }
}

/// True when the only reason a cable has no length is that it has no cable
/// type: the drawing was measured in full and the catalog is the missing piece.
/// The cause is never guessed: any other finding or unmeasured segment keeps
/// the general NON RÉSOLU badge.
pub fn only_needs_cable_type(r: &CalculationResultDto) -> bool {
    r.measured_path_um.is_some()
        && r.unresolved_segments.is_empty()
        && r.findings.iter().any(|f| f.code == "STOCK_CATALOG_MISSING")
        && !r
            .findings
            .iter()
            .any(|f| f.severity == SeverityDto::Error && f.code != "STOCK_CATALOG_MISSING")
}

/// The badge of an unresolved cable: in plain words when the cable type is
/// the only thing missing, the general NON RÉSOLU badge otherwise.
pub(crate) fn unresolved_badge_for(r: &CalculationResultDto) -> impl IntoView {
    if only_needs_cable_type(r) {
        view! { <span class="chip bad" data-testid="needs-cable-type">{tr("Type de c\u{e2}ble requis")}</span> }
            .into_any()
    } else {
        unresolved_badge().into_any()
    }
}

#[component]
pub fn RouteList(
    entries: Vec<RouteEntry>,
    selected: Signal<Option<String>>,
    on_select: Callback<String>,
    #[prop(optional)] filter: Option<Signal<String>>,
    units: Signal<UnitMode>,
) -> impl IntoView {
    let count = entries.len();
    let items = entries
        .into_iter()
        .map(|e| {
            let id = e.route_id.clone();
            let id2 = e.route_id.clone();
            let haystack = format!("{} {}", e.route_id, e.label).to_lowercase();
            let ok = shows_resolved(&e.result);
            let (dot, badge) = if let Some(state) = untraced_state(&e) {
                ("dot", view! { <span class="chip concept" data-testid="untraced-chip">{state_label(state)}</span> }.into_any())
            } else if ok {
                let um = e.result.required_length_um;
                ("dot ok", view! { <span class="mono val">{move || um.map(|v| format_length(v, units.get()))}</span> }.into_any())
            } else {
                ("dot bad", unresolved_badge_for(&e.result).into_any())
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
        <nav aria-label=tr("C\u{e2}bles") class="pane-section">
            <h2 class="pane-title">{tr("C\u{e2}bles du projet")}" "<span class="muted">{count}</span></h2>
            {(count == 0).then(|| view! {
                <ol class="start-guide" data-testid="start-guide">
                    <li>{tr("Ouvrez votre plan (bouton \u{ab}\u{a0}Ouvrir un DWG ou DXF\u{a0}\u{bb}).")}</li>
                    <li>{tr("Cliquez l'outil Parcours, puis choisissez le d\u{e9}partement.")}</li>
                    <li>{tr("Cliquez l'\u{e9}quipement de d\u{e9}part, puis celui d'arriv\u{e9}e.")}</li>
                    <li>{tr("Appuyez sur Terminer : la longueur s'affiche.")}</li>
                    <li>{tr("Choisissez le type de c\u{e2}ble, puis exportez.")}</li>
                </ol>
            })}
            <ul class="route-list">{items}</ul>
        </nav>
    }
}

/// An honest empty state for a part of the design that is not built yet.
/// A page that needs an open project: what it is for, and the way to one.
#[component]
pub fn NeedProject(text: &'static str, testid: &'static str) -> impl IntoView {
    let section = use_context::<RwSignal<crate::workspace_state::Section>>();
    view! {
        <div class="empty">
            <p data-testid=testid>{text}</p>
            {section.map(|s| view! {
                <button type="button" class="btn primary" data-testid="need-project-go"
                    on:click=move |_| s.set(crate::workspace_state::Section::Projects)>{tr("Ouvrir ou cr\u{e9}er un projet")}</button>
            })}
        </div>
    }
}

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
            from: summary.from,
            to: summary.to,
            cable_type: summary.cable_type,
            connector: summary.connector,
            notes: summary.notes,
            traced: summary.traced,
            sheet_length: summary.sheet_length,
            drawing: summary.drawing,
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
pub use crate::details::*;
pub use crate::inspector::*;
pub use crate::inventory::*;
pub use crate::project_ui::*;
pub use crate::pull_ui::*;
pub use crate::shell::*;
pub use crate::takeoff::*;

/// The long explanation of a panel, behind a question mark in its corner.
#[component]
pub fn Help(text: &'static str) -> impl IntoView {
    view! {
        <details class="help" data-testid="help">
            <summary aria-label=tr("Aide") title=tr("Aide")>"?"</summary>
            <p>{text}</p>
        </details>
    }
}

/// "Exporter (CSV)" of a list page. `kind` names the list for the backend.
#[component]
pub fn ExportCsv(
    ctl: crate::project_ui::ProjectCtl,
    kind: &'static str,
    disabled: bool,
    testid: &'static str,
) -> impl IntoView {
    view! {
        <button type="button" class="btn" data-testid=testid disabled=move || disabled || ctl.busy.get()
            on:click=move |_| ctl.on_export_list.run(kind)>{tr("Exporter (CSV)")}</button>
    }
}

/// Where the last export of that list was written, or why it was not.
#[component]
pub fn ExportNote(ctl: crate::project_ui::ProjectCtl, kind: &'static str) -> impl IntoView {
    move || {
        ctl.list_export
            .get()
            .filter(|(k, _)| *k == kind)
            .map(|(_, r)| match r {
                Ok(r) => view! { <p class="gear-note" data-testid="list-export-result"><span class="chip ok">{tr("Export \u{e9}crit")}</span>" "<span class="mono">{r.path}</span></p> }.into_any(),
                Err(e) => view! { <p role="alert" class="blockers">{e}</p> }.into_any(),
            })
    }
}
