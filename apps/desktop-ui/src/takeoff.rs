//! Project totals (stat strip, status donut) and the takeoff dock.

use crate::components::*;
use crate::format::{UnitMode, format_length};
use crate::i18n::tr;
use crate::icons;
use crate::workspace_state::{TakeoffFilter, Workspace};
use cablepath_app_dto::{
    ContributionSourceDto, ExportResultDto, SeverityDto, TakeoffGroupDto, TakeoffSummaryDto,
    ValidationIssueDto,
};
use leptos::prelude::*;

/// Canvas-style KPI ribbon: the core's project totals. Only resolved routes
/// count; the UI adds nothing.
#[component]
pub fn KpiRibbon(summary: Option<TakeoffSummaryDto>, units: Signal<UnitMode>) -> impl IntoView {
    let Some(s) = summary else {
        return view! { <section class="kpi-grid" aria-label=tr("Indicateurs")></section> }
            .into_any();
    };
    let total = match (s.resolved_count, s.total_required_resolved_um) {
        (0, _) => view! { <span class="value muted">"\u{2014}"</span> }.into_any(),
        (_, Some(t)) => view! { <span class="value mono" data-testid="takeoff-total">{move || format_length(t, units.get())}</span> }.into_any(),
        (_, None) => view! { <span class="value unresolved" data-testid="takeoff-total">{tr("D\u{c9}PASSEMENT 2^53 \u{b5}m")}</span> }.into_any(),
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
        <section class="kpi-grid" aria-label=tr("Indicateurs")>
            <div class="kpi-card total"><span class="label">{tr("C\u{e2}bles")}</span><span class="value" data-testid="kpi-routes">{s.route_count}</span></div>
            <div class="kpi-card verified"><span class="label">{tr("R\u{e9}solus")}</span><span class="value" data-testid="kpi-resolved">{s.resolved_count}</span></div>
            <div class="kpi-card blocked">
                <span class="label">{tr("Non r\u{e9}solus")}</span>
                <span class="value" data-testid="takeoff-unresolved">{unresolved}</span>
                <span class="hint">{tr("exclus du total")}</span>
            </div>
            <div class="kpi-card overall"><span class="label">{tr("Total requis (r\u{e9}solus)")}</span>{total}</div>
            <div class="kpi-card proposed"><span class="label">{tr("Stock requis")}</span><span class="value small-value mono" data-testid="takeoff-stock">{stock}</span></div>
        </section>
    }
    .into_any()
}

/// Resolved and unresolved cable counts, one line each.
#[component]
pub fn StatusCounts(resolved: u32, unresolved: u32) -> impl IntoView {
    view! {
        <section class="pane-section" aria-label=tr("Distribution des statuts")>
            <ul class="legend">
                    <li class="legend-item"><span><span class="legend-indicator ok"></span>{tr("R\u{e9}solus")}</span><span class="mono" data-testid="donut-resolved">{resolved}</span></li>
                    <li class="legend-item"><span><span class="legend-indicator bad"></span>{tr("Non r\u{e9}solus")}</span><span class="mono" data-testid="donut-unresolved">{unresolved}</span></li>
            </ul>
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
    Drawing,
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
            SortKey::Drawing => "drawing",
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
            SortKey::Drawing => e.drawing.as_ref().map(|d| d.name.clone()),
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

pub(crate) fn haystack(e: &RouteEntry) -> String {
    format!(
        "{} {} {} {} {} {}",
        e.route_id,
        e.label,
        e.from.clone().unwrap_or_default(),
        e.to.clone().unwrap_or_default(),
        e.cable_type.clone().unwrap_or_default(),
        e.drawing.as_ref().map_or("", |d| d.name.as_str())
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

/// What the takeoff table is grouped by (display; the groups and their
/// totals come from the core).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GroupBy {
    #[default]
    None,
    CableType,
    From,
    To,
    Status,
    Department,
}

impl GroupBy {
    pub const ALL: [GroupBy; 6] = [
        GroupBy::None,
        GroupBy::CableType,
        GroupBy::From,
        GroupBy::To,
        GroupBy::Status,
        GroupBy::Department,
    ];

    /// The core's `TakeoffGroupDto::by` value (`""` for no grouping).
    pub fn attr(self) -> &'static str {
        match self {
            GroupBy::None => "",
            GroupBy::CableType => "type",
            GroupBy::From => "from",
            GroupBy::To => "to",
            GroupBy::Status => "status",
            GroupBy::Department => "department",
        }
    }

    pub fn from_attr(v: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|g| g.attr() == v)
            .unwrap_or_default()
    }

    pub fn label(self) -> &'static str {
        match self {
            GroupBy::None => tr("Aucun"),
            GroupBy::CableType => tr("Type de c\u{e2}ble"),
            GroupBy::From => tr("De"),
            GroupBy::To => tr("\u{c0}"),
            GroupBy::Status => tr("Statut"),
            GroupBy::Department => tr("D\u{e9}partement"),
        }
    }
}

/// Heading of one group: its value, or what the lines lack.
pub fn group_title(by: GroupBy, key: Option<&str>) -> String {
    match (by, key) {
        (GroupBy::Status, Some("resolved")) => tr("R\u{e9}solus").into(),
        (GroupBy::Status, Some("unresolved")) => tr("Non r\u{e9}solus").into(),
        (GroupBy::Status, Some("untraced")) => tr("Non trac\u{e9}s").into(),
        (GroupBy::Department, Some(k)) => use_context::<Workspace>()
            .map_or_else(|| k.to_string(), |ws| crate::department_ui::name_of(ws, k)),
        (_, Some(k)) => k.to_string(),
        (GroupBy::CableType, None) => tr("Sans type").into(),
        (GroupBy::From, None) => tr("Sans origine (De)").into(),
        (GroupBy::To, None) => tr("Sans destination (\u{c0})").into(),
        (GroupBy::Department, None) => tr("Sans d\u{e9}partement").into(),
        _ => dash(),
    }
}

/// Key of a collapsed group in [`TakeoffGrouping::collapsed`].
fn collapse_key(by: GroupBy, key: Option<&str>) -> String {
    format!("{}\u{1f}{}", by.attr(), key.unwrap_or("\u{1f}"))
}

/// The core's groups for `by`, in display order: status groups as the core
/// lists them (problems first); value groups in natural order of their
/// value, lines without one last.
pub fn groups_for(groups: &[TakeoffGroupDto], by: GroupBy) -> Vec<TakeoffGroupDto> {
    let mut v: Vec<TakeoffGroupDto> = groups
        .iter()
        .filter(|g| by != GroupBy::None && g.by == by.attr())
        .cloned()
        .collect();
    if by != GroupBy::Status {
        v.sort_by(|a, b| match (&a.key, &b.key) {
            (Some(x), Some(y)) => natural_cmp(x, y),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        });
    }
    v
}

/// Grouping of the Takeoff page: the choice and the collapsed groups live in
/// the workspace (they survive the screen rebuild after an edit); the groups
/// come from the core with each state. `Copy`.
#[derive(Clone, Copy)]
pub struct TakeoffGrouping {
    pub by: RwSignal<GroupBy>,
    pub collapsed: RwSignal<Vec<String>>,
    pub groups: Signal<Vec<TakeoffGroupDto>>,
}

impl TakeoffGrouping {
    /// Ids of the cables inside collapsed groups (under the current grouping).
    fn folded_ids(self) -> Vec<String> {
        let by = self.by.get();
        let collapsed = self.collapsed.get();
        self.groups.with(|g| {
            groups_for(g, by)
                .into_iter()
                .filter(|g| collapsed.contains(&collapse_key(by, g.key.as_deref())))
                .flat_map(|g| g.route_ids)
                .collect()
        })
    }
}

/// Text of a core summary's resolved total ("—" when nothing is resolved).
pub fn summary_total(s: &TakeoffSummaryDto, units: UnitMode) -> String {
    match (s.resolved_count, s.total_required_resolved_um) {
        (0, _) => dash(),
        (_, Some(t)) => format_length(t, units),
        (_, None) => tr("D\u{c9}PASSEMENT 2^53 \u{b5}m").to_string(),
    }
}

/// Text of a core summary's stock pick list ("2 × 50' · 1 × 100'"); the
/// catalog revisions go in [`summary_stock_sources`].
pub fn summary_stock(s: &TakeoffSummaryDto, units: UnitMode) -> String {
    if s.stock.is_empty() {
        return dash();
    }
    let mode = units.compact();
    s.stock
        .iter()
        .map(|l| format!("{} \u{d7} {}", l.count, format_length(l.length_um, mode)))
        .collect::<Vec<_>>()
        .join(" \u{b7} ")
}

/// Catalog revisions behind a summary's stock lines, once each.
pub fn summary_stock_sources(s: &TakeoffSummaryDto) -> String {
    let mut revs: Vec<&str> = Vec::new();
    for l in &s.stock {
        if !revs.contains(&l.catalog_revision.as_str()) {
            revs.push(&l.catalog_revision);
        }
    }
    if revs.is_empty() {
        String::new()
    } else {
        format!("{} : {}", tr("Catalogue"), revs.join(", "))
    }
}

/// Inline editing of traced rows on the Takeoff page: cable type (through
/// the same all-or-nothing core command as the bulk bar, one cable) and
/// notes. `Copy`.
#[derive(Clone, Copy)]
pub struct RowEdit {
    pub ctl: TakeoffCtl,
    pub types: StoredValue<Vec<String>>,
}

/// The validation issues about one cable (route or sheet line id), in the
/// engine's order (errors first).
pub fn issues_for(issues: &[ValidationIssueDto], id: &str) -> Vec<ValidationIssueDto> {
    issues.iter().filter(|i| i.concerns(id)).cloned().collect()
}

/// Worst severity among issues (`None`: no issue).
pub fn worst(issues: &[ValidationIssueDto]) -> Option<SeverityDto> {
    issues.iter().map(|i| i.severity).min_by_key(|s| match s {
        SeverityDto::Error => 0,
        SeverityDto::Warning => 1,
        SeverityDto::Info => 2,
    })
}

/// Badge beside a cable id: worst severity among its open issues and their
/// count, every message in the tooltip. A cable whose only warnings were
/// accepted shows an "accepted" badge. Nothing when the cable has no issue.
fn validation_badge(issues: Signal<Vec<ValidationIssueDto>>, id: String) -> impl IntoView {
    move || {
        let mine = issues.with(|v| issues_for(v, &id));
        let open: Vec<ValidationIssueDto> =
            mine.iter().filter(|i| !i.accepted()).cloned().collect();
        let (class, icon, sev) = match worst(&open) {
            Some(SeverityDto::Error) => ("v-badge error", icons::x_circle().into_any(), "error"),
            Some(SeverityDto::Warning) => (
                "v-badge warning",
                icons::alert_triangle().into_any(),
                "warning",
            ),
            Some(SeverityDto::Info) => ("v-badge info", icons::minus_circle().into_any(), "info"),
            None if !mine.is_empty() => (
                "v-badge accepted",
                icons::check_circle().into_any(),
                "accepted",
            ),
            None => return None,
        };
        let title = mine
            .iter()
            .map(|i| match &i.disposition {
                Some(d) => format!(
                    "{} \u{2014} {} {} : {}",
                    crate::i18n_msg::tr_msg(&i.message),
                    tr("accept\u{e9} par"),
                    d.reviewer,
                    d.reason
                ),
                None => format!(
                    "{} \u{2014} {}",
                    crate::i18n_msg::tr_msg(&i.message),
                    crate::i18n_msg::tr_msg(&i.action)
                ),
            })
            .collect::<Vec<_>>()
            .join("\n");
        let n = if open.is_empty() {
            mine.len()
        } else {
            open.len()
        };
        Some(view! {
            <span class=class data-testid="tk-row-validation" data-severity=sev
                title=title aria-label=format!("{n} {}", tr("probl\u{e8}me(s) de validation"))>
                {icon}{(n > 1).then(|| n.to_string())}
            </span>
        })
    }
}

/// Right-click menu of a cable row: pointer position and the cable id.
type RowMenu = (i32, i32, String);

/// Copies text to the system clipboard (window only; a no-op in tests).
fn copy_text(text: &str) {
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    {
        let f = js_sys::Function::new_with_args(
            "t",
            "if (navigator.clipboard) { navigator.clipboard.writeText(t); }",
        );
        let _ = f.call1(
            &wasm_bindgen::JsValue::NULL,
            &wasm_bindgen::JsValue::from_str(text),
        );
    }
    #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
    let _ = text;
}

/// The menu itself: it only reuses what a click on the row already does
/// (select, which frames the route on the plan) and copies the id.
fn row_menu(
    ctx: RwSignal<Option<RowMenu>>,
    on_select: Callback<String>,
    x: i32,
    y: i32,
    id: String,
) -> impl IntoView {
    let frame_id = id.clone();
    let copy_id = id.clone();
    let style = format!("left: {x}px; top: {y}px;");
    view! {
        <div class="ctx-backdrop" on:click=move |_| ctx.set(None)
            on:contextmenu=move |ev: leptos::ev::MouseEvent| { ev.prevent_default(); ctx.set(None); }></div>
        <div class="menu-drop ctx-menu" role="menu" style=style data-testid="tk-row-menu" aria-label=id>
            <button type="button" role="menuitem" class="menu-item" data-testid="tk-row-menu-frame"
                on:click=move |_| { on_select.run(frame_id.clone()); ctx.set(None); }>
                {tr("Cadrer sur le plan")}
            </button>
            <button type="button" role="menuitem" class="menu-item" data-testid="tk-row-menu-copy"
                on:click=move |_| { copy_text(&copy_id); ctx.set(None); }>
                {tr("Copier l\u{2019}identifiant")}
            </button>
        </div>
    }
}

/// One row of the takeoff table.
#[allow(clippy::too_many_arguments)]
fn takeoff_row(
    e: RouteEntry,
    units: Signal<UnitMode>,
    on_select: Callback<String>,
    selected: Option<Signal<Option<String>>>,
    filter: Option<Signal<TakeoffFilter>>,
    query: Option<Signal<String>>,
    selection: Option<RwSignal<Vec<String>>>,
    folded: Signal<bool>,
    edit: Option<RowEdit>,
    issues: Option<Signal<Vec<ValidationIssueDto>>>,
    ctx: RwSignal<Option<RowMenu>>,
    show_drawing: bool,
) -> impl IntoView {
    let id = e.route_id.clone();
    let ctx_id = e.route_id.clone();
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
        folded.get() || !row_visible(f, &q, ok, &haystack)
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
        (Some(t), Some(c)) => format!("{t} \u{b7} {} {c}", tr("connecteur")),
        (Some(t), None) => t.clone(),
        _ => tr("Type de c\u{e2}ble : non choisi (catalogue par d\u{e9}faut)").to_string(),
    };
    let notes_text = if e.notes.is_empty() {
        dash()
    } else {
        e.notes.clone()
    };
    let notes_title = e.notes.clone();
    let from = e.from.clone().unwrap_or_else(dash);
    let to = e.to.clone().unwrap_or_else(dash);
    let drawing = e.drawing.as_ref().map_or_else(dash, |d| d.name.clone());
    let state = untraced_state(&e);
    let len = move |um: Option<i64>| match (state, ok, um) {
        (Some(s), _, _) => state_label(s).to_string(),
        (None, true, Some(v)) => format_length(v, units.get()),
        _ => unresolved().to_string(),
    };
    // The measured path shows once the geometry is measured, even while
    // the total is unresolved (no cable type yet).
    let measured_len = move |um: Option<i64>| match (state, um) {
        (Some(s), _) => state_label(s).to_string(),
        (None, Some(v)) => format_length(v, units.get()),
        _ => unresolved().to_string(),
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
    let label = format!("{} {}", tr("S\u{e9}lectionner"), e.route_id);
    view! {
        <tr class:sel=is_sel class:hidden=hidden class:ticked=ticked_row data-route-row=e.route_id.clone()
            on:click=move |_| on_select.run(id.clone())
            on:contextmenu=move |ev: leptos::ev::MouseEvent| {
                ev.prevent_default();
                ctx.set(Some((ev.client_x(), ev.client_y(), ctx_id.clone())));
            }>
            <td class="chk" on:click=|ev| ev.stop_propagation()>
                <input type="checkbox" disabled=selection.is_none() aria-label=label data-testid="tk-row-check"
                    prop:checked=ticked on:change=tick />
            </td>
            <td class="mono">
                <button type="button" class="linklike" on:click=move |ev| { ev.stop_propagation(); on_select.run(click_id.clone()); }>{e.route_id.clone()}</button>
                {issues.map(|v| validation_badge(v, e.route_id.clone()))}
            </td>
            {match edit.filter(|_| e.traced) {
                Some(ed) => type_cell(ed, e.route_id.clone(), e.cable_type.clone(), cable_title).into_any(),
                None => view! { <td class="mono" data-col="cable-type" title=cable_title>{cable_type}</td> }.into_any(),
            }}
            <td class="mono" data-col="from">{from}</td>
            <td class="mono" data-col="to">{to}</td>
            {department_cell(e.route_id.clone())}
            {show_drawing.then(|| view! { <td class="mono" data-col="drawing" title=drawing.clone()>{drawing.clone()}</td> })}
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
            {match edit.filter(|_| e.traced) {
                Some(ed) => notes_cell(ed, e.route_id.clone(), e.notes.clone()).into_any(),
                None => view! { <td class="muted" data-col="notes" title=notes_title>{notes_text}</td> }.into_any(),
            }}
        </tr>
    }
}

/// Inline cable type of a traced row: a choice saves at once (one cable,
/// same core command as the bulk bar).
fn type_cell(ed: RowEdit, id: String, current: Option<String>, title: String) -> impl IntoView {
    let mut names = ed.types.get_value();
    if let Some(c) = current.as_ref().filter(|c| !names.contains(c)) {
        names.insert(0, c.clone());
    }
    let now = current.clone().unwrap_or_default();
    let options = names
        .into_iter()
        .map(|t| {
            let on = Some(&t) == current.as_ref();
            view! { <option value=t.clone() selected=on>{t.clone()}</option> }
        })
        .collect_view();
    let label = format!("{} {id}", tr("Type de c\u{e2}ble de"));
    let change = move |ev: leptos::ev::Event| {
        let v = event_target_value(&ev);
        if v != now {
            let family = (!v.is_empty()).then_some(v);
            ed.ctl.on_assign.run((vec![id.clone()], family));
        }
    };
    view! {
        <td class="mono edit" data-col="cable-type" title=title on:click=|ev| ev.stop_propagation()>
            <select class="cell-input" data-testid="tk-row-type" aria-label=label
                disabled=move || ed.ctl.busy.get() on:change=change>
                <option value="" selected=current.is_none()>"\u{2014}"</option>
                {options}
            </select>
        </td>
    }
}

/// Inline notes of a traced row: saved when the field loses focus (Enter
/// too), only when the text changed.
fn notes_cell(ed: RowEdit, id: String, notes: String) -> impl IntoView {
    let label = format!("{} {id}", tr("Notes de"));
    let original = notes.clone();
    let save = move |ev: leptos::ev::FocusEvent| {
        let typed = event_target_value(&ev);
        let typed = typed.trim();
        if typed != original.trim() {
            ed.ctl.on_set_notes.run((id.clone(), typed.to_string()));
        }
    };
    let enter = move |ev: leptos::ev::KeyboardEvent| {
        if ev.key() == "Enter" {
            ev.prevent_default();
            // The blur handler does the save, once.
            let _ = event_target::<leptos::web_sys::HtmlInputElement>(&ev).blur();
        }
    };
    view! {
        <td class="edit" data-col="notes" on:click=|ev| ev.stop_propagation()>
            <input type="text" class="cell-input" data-testid="tk-row-notes" aria-label=label
                placeholder="\u{2014}" value=notes.clone() title=notes
                disabled=move || ed.ctl.busy.get() on:blur=save on:keydown=enter />
        </td>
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
    /// Groups from the core (Takeoff page); absent: one flat list.
    #[prop(optional)]
    grouping: Option<TakeoffGrouping>,
    /// Inline type and notes on traced rows (open project only).
    #[prop(optional)]
    edit: Option<RowEdit>,
    /// Validation issues (badge beside each cable id).
    #[prop(optional)]
    issues: Option<Signal<Vec<ValidationIssueDto>>>,
) -> impl IntoView {
    let sort: RwSignal<Option<(SortKey, bool)>> = RwSignal::new(None);
    let ctx: RwSignal<Option<RowMenu>> = RwSignal::new(None);
    // Only a project with several drawings names them.
    let show_drawing = entries.iter().any(|e| e.drawing.is_some());
    let entries = StoredValue::new(entries);
    let shown_in = move |ids: &[String]| {
        let f = filter.map(|f| f.get()).unwrap_or_default();
        let q = query.map(|q| q.get()).unwrap_or_default();
        entries.with_value(|v| {
            v.iter()
                .filter(|e| ids.contains(&e.route_id))
                .filter(|e| row_visible(f, &q, shows_resolved(&e.result), &haystack(e)))
                .count()
        })
    };
    let row = move |e: RouteEntry, folded: Signal<bool>| {
        takeoff_row(
            e,
            units,
            on_select,
            selected,
            filter,
            query,
            selection,
            folded,
            edit,
            issues,
            ctx,
            show_drawing,
        )
    };
    let rows = move || {
        let mut v = entries.get_value();
        if let Some((k, desc)) = sort.get() {
            sort_entries(&mut v, k, desc);
        }
        let groups = grouping
            .map(|g| g.groups.with(|all| groups_for(all, g.by.get())))
            .unwrap_or_default();
        let (Some(gr), false) = (grouping, groups.is_empty()) else {
            return v
                .into_iter()
                .map(|e| row(e, Signal::stored(false)))
                .collect_view()
                .into_any();
        };
        let by = gr.by.get_untracked();
        let mut out = Vec::new();
        for g in groups {
            let ck = collapse_key(by, g.key.as_deref());
            let ck2 = ck.clone();
            let is_folded = Signal::derive(move || gr.collapsed.with(|c| c.contains(&ck)));
            let (mine, rest): (Vec<RouteEntry>, Vec<RouteEntry>) = v
                .into_iter()
                .partition(|e| g.route_ids.contains(&e.route_id));
            v = rest;
            let n = g.route_ids.len();
            let ids = g.route_ids.clone();
            let ids2 = g.route_ids.clone();
            let shown = move || shown_in(&ids);
            let empty = move || shown_in(&ids2) == 0;
            let summary = g.summary.clone();
            let summary2 = g.summary.clone();
            let stock_title = summary_stock_sources(&g.summary);
            let unresolved = g.summary.unresolved_route_ids.len();
            let title = group_title(by, g.key.as_deref());
            let toggle = move |_| {
                gr.collapsed.update(|c| {
                    if let Some(i) = c.iter().position(|x| *x == ck2) {
                        c.remove(i);
                    } else {
                        c.push(ck2.clone());
                    }
                })
            };
            out.push(view! {
                <tr class="group-row" class:hidden=empty data-group=g.key.clone().unwrap_or_default() data-testid="tk-group">
                    <td class="chk">
                        <button type="button" class="th-sort" data-testid="tk-group-toggle"
                            aria-expanded=move || (!is_folded.get()).to_string()
                            aria-label=format!("{} : {title}", tr("Replier ou d\u{e9}plier"))
                            on:click=toggle>{move || if is_folded.get() { "\u{25b8}" } else { "\u{25be}" }}</button>
                    </td>
                    <td colspan=if show_drawing { "6" } else { "5" }>
                        <strong data-testid="tk-group-title">{title.clone()}</strong>
                        <span class="muted small" data-testid="tk-group-count">{move || {
                            let s = shown();
                            let base = if n == 1 { tr("1 c\u{e2}ble").to_string() } else { format!("{n} {}", tr("c\u{e2}bles")) };
                            if s == n { format!(" \u{b7} {base}") } else { format!(" \u{b7} {s} {} {base}", tr("affich\u{e9}(s) sur")) }
                        }}</span>
                    </td>
                    <td></td>
                    <td></td>
                    <td class="mono num" data-testid="tk-group-total"
                        title=tr("Total du groupe calcul\u{e9} par le moteur (c\u{e2}bles r\u{e9}solus du groupe, ind\u{e9}pendant du filtre)")>
                        {move || summary_total(&summary, units.get())}
                    </td>
                    <td class="mono num" colspan="2" data-testid="tk-group-stock" title=stock_title>{move || summary_stock(&summary2, units.get())}</td>
                    <td class="muted small" data-testid="tk-group-unresolved">{match unresolved {
                        0 => String::new(),
                        1 => tr("1 non r\u{e9}solu").to_string(),
                        k => format!("{k} {}", tr("non r\u{e9}solus")),
                    }}</td>
                </tr>
            }.into_any());
            for e in mine {
                out.push(row(e, is_folded).into_any());
            }
        }
        // Lines the groups do not list yet (never expected): shown, ungrouped.
        for e in v {
            out.push(row(e, Signal::stored(false)).into_any());
        }
        out.collect_view().into_any()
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
                    title=tr("Trier (encore : inverser, puis ordre de la liste)")>{text}{arrow}</button>
            </th>
        }
    };
    // Header box: ticks every row shown (filter and search), or clears them.
    let all_shown = move || {
        let f = filter.map(|f| f.get()).unwrap_or_default();
        let q = query.map(|q| q.get()).unwrap_or_default();
        let folded = grouping.map(|g| g.folded_ids()).unwrap_or_default();
        entries.with_value(|v| {
            let mut ids = visible_ids(v, f, &q);
            ids.retain(|id| !folded.contains(id));
            ids
        })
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
                <th class="chk"><input type="checkbox" disabled=selection.is_none() aria-label=tr("Tout s\u{e9}lectionner (lignes affich\u{e9}es)")
                    data-testid="tk-check-all" prop:checked=all_ticked on:change=tick_all /></th>
                {head("#", SortKey::Id, false)}
                {head(tr("Type de c\u{e2}ble"), SortKey::CableType, false)}
                {head(tr("De"), SortKey::From, false)}
                {head(tr("\u{c0}"), SortKey::To, false)}
                <th>{tr("D\u{e9}partement")}</th>
                {show_drawing.then(|| head(tr("Plan"), SortKey::Drawing, false))}
                {head(tr("Longueur mesur\u{e9}e"), SortKey::Measured, true)}
                <th class="num">{tr("R\u{e8}gles")}</th>
                {head(tr("Longueur totale"), SortKey::Total, true)}
                <th class="num">{tr("Touret")}</th>
                <th class="num" title=tr("Texte de la feuille de tirage : preuve seulement, jamais utilis\u{e9} dans un calcul")>{tr("Longueur feuille")}</th>
                <th>{tr("Notes")}</th>
            </tr></thead>
            <tbody>{rows}</tbody>
        </table>
        {move || ctx.get().map(|(x, y, id)| row_menu(ctx, on_select, x, y, id))}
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
    /// Table shown (the kept signal of the workspace); absent: the schedule.
    #[prop(optional)]
    tab: Option<RwSignal<crate::schedule_tabs::BottomTab>>,
    filter: RwSignal<TakeoffFilter>,
    search: RwSignal<String>,
    search_ref: NodeRef<leptos::html::Input>,
    /// Opens the export card (absent: the button stays disabled).
    #[prop(default = None)]
    on_export: Option<Callback<()>>,
    /// Validation issues of the open project (badge beside each id).
    #[prop(default = None)]
    issues: Option<Signal<Vec<ValidationIssueDto>>>,
) -> impl IntoView {
    let height = height.unwrap_or_else(|| RwSignal::new(180.0_f64));
    let tab = tab.unwrap_or_else(|| RwSignal::new(crate::schedule_tabs::BottomTab::default()));
    let extra = entries.clone();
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
            (_, None) => tr("D\u{c9}PASSEMENT 2^53 \u{b5}m").to_string(),
        },
    };
    let filter_button = move |f: TakeoffFilter, text: &'static str| {
        view! {
            <button type="button" aria-pressed=move || (filter.get() == f).to_string()
                on:click=move |_| filter.set(f)>{text}</button>
        }
    };
    view! {
        <section class="takeoff" class:open=move || open.get() aria-label=tr("Takeoff c\u{e2}bles") data-testid="takeoff-panel">
            <div
                class="dock-handle"
                class:hidden=move || !open.get()
                role="separator"
                aria-orientation="horizontal"
                aria-label=tr("Redimensionner le panneau takeoff")
                tabindex="0"
                data-testid="dock-handle"
                on:pointerdown=move |ev| {
                    ev.prevent_default();
                    drag.set(Some((f64::from(ev.client_y()), height.get_untracked())));
                }
                on:keydown=on_key
            ></div>
            <header class="tk-head">
                <h2 class:hidden=move || open.get()>{tr("C\u{e2}bles")}</h2>
                <div class="tk-tabs" role="tablist" aria-label=tr("Tableaux du panneau") class:hidden=move || !open.get()>
                    {crate::schedule_tabs::BottomTab::ALL.map(|t| view! {
                        <button type="button" role="tab" data-testid=format!("bottom-tab-{}", t.code())
                            aria-selected=move || if tab.get() == t { "true" } else { "false" }
                            on:click=move |_| tab.set(t)>{t.label()}</button>
                    }).collect_view()}
                </div>
                <span class="spacer"></span>
                <label class="search">
                    {icons::search()}
                    <input type="search" node_ref=search_ref aria-label=tr("Rechercher un c\u{e2}ble")
                        placeholder=tr("ID, De, \u{c0} ou libell\u{e9}")
                        prop:value=move || search.get()
                        on:input=move |ev| search.set(event_target_value(&ev)) />
                </label>
                <div class="seg-control" role="group" aria-label=tr("Filtre") data-testid="takeoff-filter">
                    {filter_button(TakeoffFilter::All, tr("Tous"))}
                    {filter_button(TakeoffFilter::Resolved, tr("R\u{e9}solus"))}
                    {filter_button(TakeoffFilter::Unresolved, tr("Non r\u{e9}solus"))}
                </div>
                <button type="button" class="btn" disabled=on_export.is_none() data-testid="takeoff-export"
                    title=if on_export.is_some() { tr("Exporter : CSV, Excel ou PDF (section Rapports)") } else { tr("Exports : \u{e0} venir (M3)") }
                    on:click=move |_| if let Some(cb) = on_export { cb.run(()) }>{tr("Exporter")}{icons::chevron_down()}</button>
                <button type="button" class="btn icon-btn" data-testid="takeoff-collapse"
                    aria-expanded=move || if open.get() { "true" } else { "false" }
                    aria-label=move || if open.get() { tr("R\u{e9}duire le panneau takeoff") } else { tr("D\u{e9}velopper le panneau takeoff") }
                    on:click=move |_| open.update(|o| *o = !*o)>
                    {move || if open.get() { icons::chevron_down().into_any() } else { icons::chevron_up().into_any() }}
                </button>
            </header>
            <div class="drawer-body" data-testid="takeoff-table">
                <div class="drawer-clip">
                    <div class="tk-scroll" class:tracks-on=move || tab.get() == crate::schedule_tabs::BottomTab::Tracks style:height=move || format!("{:.0}px", height.get())>
                        <div class="tk-other" class:hidden=move || tab.get() == crate::schedule_tabs::BottomTab::Schedule>
                            {move || match tab.get() {
                                crate::schedule_tabs::BottomTab::Schedule => ().into_any(),
                                crate::schedule_tabs::BottomTab::Tracks => view! { <crate::tracks_ui::TracksTab entries=extra.clone() units=units
                                    selected=selected.unwrap_or_else(|| Signal::stored(None)) on_select=on_select
                                    filter=Signal::from(filter) query=Signal::from(search) /> }.into_any(),
                                crate::schedule_tabs::BottomTab::PullSheets => view! { <crate::schedule_tabs::PullSheetsTab entries=extra.clone() /> }.into_any(),
                                crate::schedule_tabs::BottomTab::Groups => view! { <crate::schedule_tabs::GroupsTab entries=extra.clone() /> }.into_any(),
                                crate::schedule_tabs::BottomTab::Statistics => view! { <crate::schedule_tabs::StatsTab entries=extra.clone() /> }.into_any(),
                            }}
                        </div>
                        <div class="tk-main" class:hidden=move || tab.get() != crate::schedule_tabs::BottomTab::Schedule>
                        {match issues {
                            Some(v) => view! { <TakeoffTable entries=entries units=units on_select=on_select
                                selected=selected.unwrap_or_else(|| Signal::stored(None))
                                filter=Signal::from(filter) query=Signal::from(search) issues=v /> }.into_any(),
                            None => view! { <TakeoffTable entries=entries units=units on_select=on_select
                                selected=selected.unwrap_or_else(|| Signal::stored(None))
                                filter=Signal::from(filter) query=Signal::from(search) /> }.into_any(),
                        }}
                        </div>
                    </div>
                    <footer class="tk-foot" data-testid="takeoff-footer">
                        <span data-testid="footer-count">{move || match shown() { 1 => tr("1 c\u{e2}ble").to_string(), n => format!("{n} {}", tr("c\u{e2}bles")) }}</span>
                        <span class="sep" aria-hidden="true">"|"</span>
                        <span title=tr("Total du projet calcul\u{e9} par le moteur, ind\u{e9}pendant du filtre et de la recherche")>{tr("total projet ")}<span class="mono" data-testid="footer-total">{total}</span>{tr(" (r\u{e9}solus)")}</span>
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
        <aside class="export-card" aria-label=tr("Options d'export") data-testid="export-options">
            <div class="ex-inner">
                <h2>{icons::download()}{tr("Options d'export")}</h2>
                <div class="ex-list">
                    {option(tr("Takeoff CSV"))}
                    {option(tr("Rapport d\u{e9}taill\u{e9} PDF"))}
                    {option(tr("Annotations du plan PDF"))}
                </div>
                <button type="button" class="btn primary" disabled=true title=tr("Exports : \u{e0} venir (M3)")>{tr("Tout exporter")}</button>
                <span class="chip concept mini">{tr("M3 : exports \u{e0} venir")}</span>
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
    /// (cable ids, department key or `None` to clear): one save, all or nothing.
    pub on_assign_department: Callback<(Vec<String>, Option<String>)>,
    /// (`"csv"`, `"xlsx"` or `"pdf"`, cable ids in list order).
    pub on_export: Callback<(&'static str, Vec<String>)>,
    /// (cable id, notes): inline notes of a traced row.
    pub on_set_notes: Callback<(String, String)>,
    /// Ids of the applied pull sheet's lines (only these take a bulk De/À).
    pub sheet_ids: Signal<Vec<String>>,
    /// (sheet line ids, `"from"` or `"to"`, value or `None` to put the
    /// sheet's value back): manual edits, one save, all or nothing.
    pub on_edit_ends: Callback<(Vec<String>, &'static str, Option<String>)>,
    /// Bulk De/À field (`"from"` or `"to"`) and value typed, kept across
    /// the screen rebuild after each save.
    pub end_field: RwSignal<&'static str>,
    pub end_value: RwSignal<String>,
    /// The cable list grouped by the core, from each saved state.
    pub groups: RwSignal<Vec<TakeoffGroupDto>>,
    /// Project validation issues (spec §12), from each saved state.
    pub issues: Signal<Vec<ValidationIssueDto>>,
}

impl TakeoffCtl {
    /// Handles that do nothing (tests and the build without a backend).
    pub fn inert() -> Self {
        TakeoffCtl {
            busy: Signal::stored(false),
            error: RwSignal::new(None),
            exported: RwSignal::new(None),
            on_assign: Callback::new(|_: (Vec<String>, Option<String>)| {}),
            on_assign_department: Callback::new(|_: (Vec<String>, Option<String>)| {}),
            on_export: Callback::new(|_: (&'static str, Vec<String>)| {}),
            on_set_notes: Callback::new(|_: (String, String)| {}),
            sheet_ids: Signal::stored(Vec::new()),
            on_edit_ends: Callback::new(|_: (Vec<String>, &'static str, Option<String>)| {}),
            end_field: RwSignal::new("from"),
            end_value: RwSignal::new(String::new()),
            groups: RwSignal::new(Vec::new()),
            issues: Signal::stored(Vec::new()),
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
    // Department of the selection (cable paths only, like the type).
    let dept_choice = RwSignal::new(String::new());
    let dept_ws = use_context::<Workspace>();
    let dept_options = move || {
        dept_ws.map(|ws| {
            ws.departments
                .get()
                .into_iter()
                .map(|d| {
                    let name = crate::department_ui::dept_name(&d);
                    view! { <option value=d.key.clone()>{name}</option> }
                })
                .collect_view()
        })
    };
    let assign_dept = move |_| {
        let c = dept_choice.get_untracked();
        let dept = (c != CLEAR_TYPE).then_some(c);
        ctl.on_assign_department.run((ids(), dept));
    };
    let dept_blocked = move || {
        ctl.busy.get()
            || count() == 0
            || dept_choice.with(String::is_empty)
            || !untraced().is_empty()
    };
    // "Valider la sélection": show the ticked cables' issues (live).
    let checked = RwSignal::new(false);
    // Bulk De/À: sheet lines only.
    let (end_field, end_value) = (ctl.end_field, ctl.end_value);
    let not_sheet = move || {
        let sheet = ctl.sheet_ids.get();
        ids()
            .into_iter()
            .filter(|id| !sheet.contains(id))
            .collect::<Vec<_>>()
    };
    let ends_blocked = move || ctl.busy.get() || count() == 0 || !not_sheet().is_empty();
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
                    {format!("{} {} \u{b7} {} {} : {}", x.route_count, tr("c\u{e2}ble(s) export\u{e9}(s)"), x.unresolved_count, tr("non r\u{e9}solu(s)"), x.path)}
                </p>
            }.into_any(),
            Err(e) => view! { <p class="chip warn" role="alert" data-testid="tk-bulk-error">{e}</p> }.into_any(),
        })
    };
    view! {
        <section class="bulk-bar" aria-label=tr("Actions sur la s\u{e9}lection") data-testid="tk-bulk">
            <div class="bulk-row">
                <strong data-testid="tk-selected-count">{move || match count() {
                    0 => tr("Aucun c\u{e2}ble s\u{e9}lectionn\u{e9}").to_string(),
                    1 => tr("1 c\u{e2}ble s\u{e9}lectionn\u{e9}").to_string(),
                    n => format!("{n} {}", tr("c\u{e2}bles s\u{e9}lectionn\u{e9}s")),
                }}</strong>
                <button type="button" class="btn" data-testid="tk-clear"
                    disabled=move || count() == 0 on:click=move |_| selection.set(Vec::new())>{tr("D\u{e9}s\u{e9}lectionner")}</button>
                <span class="sep" aria-hidden="true"></span>
                <label class="bulk-field">
                    <span>{tr("Type de c\u{e2}ble")}</span>
                    <select data-testid="tk-bulk-type" aria-label=tr("Type de c\u{e2}ble \u{e0} attribuer")
                        disabled=move || !has_types || ctl.busy.get()
                        prop:value=move || choice.get()
                        on:change=move |ev| choice.set(event_target_value(&ev))>
                        <option value="">{if has_types { tr("\u{2014} choisir \u{2014}") } else { tr("aucun type (biblioth\u{e8}que ou inventaire)") }}</option>
                        <option value=CLEAR_TYPE>{tr("Retirer le type")}</option>
                        {options}
                    </select>
                </label>
                <button type="button" class="btn primary" data-testid="tk-bulk-assign"
                    disabled=blocked on:click=assign>{tr("Attribuer \u{e0} la s\u{e9}lection")}</button>
                <label class="bulk-field">
                    <span>{tr("D\u{e9}partement")}</span>
                    <select data-testid="tk-bulk-department" aria-label=tr("D\u{e9}partement \u{e0} attribuer")
                        disabled=move || ctl.busy.get()
                        prop:value=move || dept_choice.get()
                        on:change=move |ev| dept_choice.set(event_target_value(&ev))>
                        <option value="">{tr("\u{2014} choisir \u{2014}")}</option>
                        <option value=CLEAR_TYPE>{tr("Retirer le d\u{e9}partement")}</option>
                        {dept_options}
                    </select>
                </label>
                <button type="button" class="btn primary" data-testid="tk-bulk-department-assign"
                    disabled=dept_blocked on:click=assign_dept>{tr("Attribuer \u{e0} la s\u{e9}lection")}</button>
                <button type="button" class="btn" data-testid="tk-validate"
                    aria-pressed=move || checked.get().to_string()
                    disabled=move || count() == 0
                    title=tr("Afficher les probl\u{e8}mes de validation des c\u{e2}bles coch\u{e9}s")
                    on:click=move |_| checked.update(|c| *c = !*c)>{tr("Valider la s\u{e9}lection")}</button>
                <span class="sep" aria-hidden="true"></span>
                <span class="eyebrow">{tr("Exporter la s\u{e9}lection")}</span>
                {export_button("csv", "CSV")}
                {export_button("xlsx", "Excel")}
                {export_button("pdf", "PDF")}
            </div>
            {move || checked.get().then(|| {
                let ids = ids();
                let mine: Vec<ValidationIssueDto> = ctl.issues.with(|v| {
                    v.iter()
                        .filter(|i| ids.iter().any(|id| i.concerns(id)))
                        .cloned()
                        .collect()
                });
                let (e, _, n) = crate::validation_ui::counts(&mine);
                let w = crate::validation_ui::warnings_text(&mine);
                if mine.is_empty() {
                    return view! {
                        <p class="chip ok" role="status" data-testid="tk-validate-clean">
                            {format!("{} {} {}", tr("Aucun probl\u{e8}me de validation sur les"), ids.len(), tr("c\u{e2}ble(s) s\u{e9}lectionn\u{e9}(s)."))}
                        </p>
                    }.into_any();
                }
                let rows = mine.into_iter().map(|i| {
                    let class = match i.severity {
                        SeverityDto::Error => "v-mini error",
                        SeverityDto::Warning if i.accepted() => "v-mini accepted",
                        SeverityDto::Warning => "v-mini warning",
                        SeverityDto::Info => "v-mini info",
                    };
                    let after = match &i.disposition {
                        Some(d) => format!(" \u{2014} {} {} : {}", tr("accept\u{e9} par"), d.reviewer, d.reason),
                        None => format!(" \u{2014} {}", crate::i18n_msg::tr_msg(&i.action)),
                    };
                    view! {
                        <li class=class data-testid="tk-validate-issue" data-accepted=i.accepted().to_string()>
                            <span class="mono">{i.object_id.clone().unwrap_or_default()}</span>" "{crate::i18n_msg::tr_msg(&i.message)}
                            <span class="muted">{after}</span>
                        </li>
                    }
                }).collect_view();
                view! {
                    <div class="bulk-validate" data-testid="tk-validate-result" role="status">
                        <strong>{format!("{} : {e} {} \u{b7} {w} \u{b7} {n} {}", tr("S\u{e9}lection"), tr("erreur(s)"), tr("info(s)"))}</strong>
                        <ul>{rows}</ul>
                    </div>
                }.into_any()
            })}
            {move || ctl.sheet_ids.with(|v| !v.is_empty()).then(|| {
                let field_attr = move || end_field.get();
                view! {
                    <div class="bulk-row" data-testid="tk-bulk-ends">
                        <span class="eyebrow">{tr("Feuille de tirage")}</span>
                        <label class="bulk-field">
                            <select data-testid="tk-bulk-end-field" aria-label=tr("Champ \u{e0} modifier")
                                prop:value=field_attr
                                on:change=move |ev| end_field.set(if event_target_value(&ev) == "to" { "to" } else { "from" })>
                                <option value="from">{tr("De")}</option>
                                <option value="to">{tr("\u{c0}")}</option>
                            </select>
                        </label>
                        <input type="text" class="mono" data-testid="tk-bulk-end-value"
                            aria-label=tr("Nouvelle valeur") placeholder=tr("ex. RACK-02")
                            prop:value=move || end_value.get()
                            on:input=move |ev| end_value.set(event_target_value(&ev)) />
                        <button type="button" class="btn primary" data-testid="tk-bulk-end-apply"
                            disabled=move || ends_blocked() || end_value.with(|v| v.trim().is_empty())
                            on:click=move |_| ctl.on_edit_ends.run((ids(), end_field.get_untracked(), Some(end_value.get_untracked())))>
                            {tr("Appliquer aux lignes")}</button>
                        <button type="button" class="btn" data-testid="tk-bulk-end-revert"
                            title=tr("Remettre la valeur de la feuille sur les lignes s\u{e9}lectionn\u{e9}es")
                            disabled=ends_blocked
                            on:click=move |_| ctl.on_edit_ends.run((ids(), end_field.get_untracked(), None))>
                            {tr("R\u{e9}tablir la feuille")}</button>
                        <span class="muted small">{tr("Modification manuelle : la valeur de la feuille est conserv\u{e9}e.")}</span>
                    </div>
                }
            })}
            {move || {
                let n = not_sheet();
                (count() > 0 && !n.is_empty() && ctl.sheet_ids.with(|v| !v.is_empty())).then(|| view! {
                    <p class="chip warn" role="note" data-testid="tk-bulk-not-sheet">
                        {format!("{} : {}. {}", tr("Pas des lignes de la feuille"), n.join(", "), tr("De et \u{c0} d'un parcours trac\u{e9} viennent du plan : retirez-les de la s\u{e9}lection pour modifier De ou \u{c0}."))}
                    </p>
                })
            }}
            {move || {
                let u = untraced();
                (!u.is_empty()).then(|| view! {
                    <p class="chip warn" role="note" data-testid="tk-bulk-untraced">
                        {format!("{} : {}. {}", tr("Non trac\u{e9}(s) dans la s\u{e9}lection"), u.join(", "), tr("Le type s'attribue aux parcours trac\u{e9}s seulement : tracez-les ou retirez-les de la s\u{e9}lection."))}
                    </p>
                })
            }}
            {move || ctl.error.get().map(|e| view! { <p class="chip warn" role="alert" data-testid="tk-bulk-error">{e}</p> })}
            {exported}
        </section>
    }
}

/// Department of a cable: colour swatch and name (display only).
fn department_cell(route_id: String) -> impl IntoView {
    let ws = use_context::<Workspace>();
    view! {
        <td class="mono" data-col="department">{move || {
            let ws = ws?;
            let key = ws.route_depts.with(|m| m.get(&route_id).cloned())?;
            let color = crate::department_ui::color_of(ws, &key);
            Some(view! {
                <i class="layer-sw" style:background=color></i>
                {crate::department_ui::name_of(ws, &key)}
            })
        }}</td>
    }
}
