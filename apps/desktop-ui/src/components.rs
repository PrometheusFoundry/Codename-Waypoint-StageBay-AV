use crate::findings::{severity_name, sort_findings};
use crate::format::{format_metres, rule_kind_label};
use cablepath_app_dto::{
    CalculationResultDto, ContributionSourceDto, FindingDto, RouteSummary, SeverityDto,
    StockSelectionDto,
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
/// UNRESOLVED.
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

#[component]
pub fn RouteList(
    entries: Vec<RouteEntry>,
    selected: Signal<Option<String>>,
    on_select: Callback<String>,
) -> impl IntoView {
    let items = entries
        .into_iter()
        .map(|e| {
            let id = e.route_id.clone();
            let id2 = e.route_id.clone();
            let (cls, label) = if shows_resolved(&e.result) {
                ("badge ok", "Resolved")
            } else {
                ("badge bad", "UNRESOLVED")
            };
            view! {
                <li>
                    <button
                        type="button"
                        aria-current=move || (selected.get().as_deref() == Some(id.as_str())).then_some("true")
                        on:click=move |_| on_select.run(id2.clone())
                    >
                        <span>{e.label.clone()}</span>
                        <span class=cls>{label}</span>
                    </button>
                </li>
            }
        })
        .collect_view();
    view! {
        <nav aria-label="Routes" class="panel">
            <h2>"Routes"</h2>
            <ul class="route-list">{items}</ul>
        </nav>
    }
}

fn value(id: &'static str, um: Option<i64>) -> impl IntoView {
    match um {
        None => {
            view! { <strong data-testid=id class="unresolved">"UNRESOLVED"</strong> }.into_any()
        }
        Some(v) => view! { <strong data-testid=id>{format_metres(v)}</strong> }.into_any(),
    }
}

/// Shows the core's numbers only. It never adds lengths together.
#[component]
pub fn Breakdown(result: CalculationResultDto) -> impl IntoView {
    let blocking: Vec<FindingDto> = sort_findings(&result.findings)
        .into_iter()
        .filter(|f| f.severity == SeverityDto::Error)
        .collect();
    let not_resolved = !shows_resolved(&result);
    let rows = result
        .contributions
        .iter()
        .map(|c| {
            let src = match &c.source {
                ContributionSourceDto::Segment { segment_id, source } => {
                    format!("{segment_id} \u{b7} {source}")
                }
                ContributionSourceDto::Rule {
                    rule_id,
                    kind,
                    revision,
                } => format!("{rule_id} \u{b7} {} r{revision}", rule_kind_label(*kind)),
            };
            view! {
                <li>
                    <span>{c.label.clone()}</span>
                    <span class="muted">{src}</span>
                    <span>{format_metres(c.length_um)}</span>
                </li>
            }
        })
        .collect_view();
    let unresolved_rows = result
        .unresolved_segments
        .iter()
        .map(|u| {
            view! {
                <li class="unresolved-row" data-testid="unresolved-segment">
                    <span>{format!("segment {}", u.segment_id)}<br /><span class="muted">{u.reason.clone()}</span></span>
                    <span class="muted">{format!("{} \u{b7} {}", u.segment_id, u.source)}</span>
                    <strong class="unresolved">"UNRESOLVED"</strong>
                </li>
            }
        })
        .collect_view();
    let stock = match &result.stock {
        StockSelectionDto::Selected {
            length_um,
            catalog_revision,
        } => view! {
            <strong data-testid="selected-stock">
                {format_metres(*length_um)}" "<span class="muted">"("{catalog_revision.clone()}")"</span>
            </strong>
        }
        .into_any(),
        StockSelectionDto::Unresolved => {
            view! { <strong data-testid="selected-stock" class="unresolved">"UNRESOLVED"</strong> }
                .into_any()
        }
    };
    let blockers = not_resolved.then(|| {
        let body = if blocking.is_empty() {
            view! { <p>"The result is not resolved, but the core reported no Error finding. Do not use these values."</p> }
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
                <h3>"Blocking findings"</h3>
                {body}
            </div>
        }
    });
    let marker = not_resolved.then(|| {
        view! { <p class="unresolved not-resolved" data-testid="not-resolved">"NOT RESOLVED"</p> }
    });
    view! {
        <section aria-label="Calculation" class="panel">
            <h2>"Route "{result.route_id.clone()}</h2>
            <ol class="contributions">{rows}{unresolved_rows}</ol>
            {marker}
            <dl class="totals">
                <dt>"Measured path"</dt>
                <dd>{value("measured-path", result.measured_path_um)}</dd>
                <dt>"Required length"</dt>
                <dd>{value("required-length", result.required_length_um)}</dd>
                <dt>"Selected stock"</dt>
                <dd>{stock}</dd>
            </dl>
            {blockers}
        </section>
    }
}

#[component]
pub fn FindingsPanel(findings: Vec<FindingDto>) -> impl IntoView {
    let sorted = sort_findings(&findings);
    let body = if sorted.is_empty() {
        view! { <p class="muted">"No findings."</p> }.into_any()
    } else {
        let items = sorted
            .into_iter()
            .map(|f| {
                let sev = severity_name(f.severity);
                view! {
                    <li class=format!("finding sev-{sev}") data-severity=sev>
                        <strong>{sev}</strong>" "<code>{f.code}</code>" "
                        <span class="muted">{f.subject}</span>
                        <p>{f.message}</p>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="findings">{items}</ul> }.into_any()
    };
    view! {
        <section aria-label="Findings" class="panel">
            <h2>"Findings"</h2>
            {body}
        </section>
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
        <section aria-label="Project" class="project-toolbar panel">
            <label>
                "Project folder (.cablepath) "
                <input
                    type="text"
                    data-testid="project-path"
                    placeholder="C:\\Projects\\Venue.cablepath"
                    value=path.get_untracked()
                    prop:value=move || path.get()
                    on:input=move |ev| set_path.set(event_target_value(&ev))
                />
            </label>
            {button(ProjectAction::New, "New project")}
            {button(ProjectAction::Open, "Open project")}
            {button(ProjectAction::SaveDemo, "Save synthetic demo")}
            <p class="muted" data-testid="active-project">
                {move || match active_path.get() {
                    Some(p) => format!("Active project: {p}"),
                    None => "Active project: built-in synthetic sample (not saved)".to_string(),
                }}
            </p>
            {move || error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="project-error">{e}</p> })}
        </section>
    }
    .into_any()
}

/// Pairs each route with its result from one snapshot. A count or id
/// mismatch is an error; the banner flag comes from the route summaries.
pub fn entries_from_snapshot(
    snapshot: cablepath_app_dto::ProjectSnapshotDto,
) -> Result<(Vec<RouteEntry>, bool), String> {
    let synthetic = any_synthetic(&snapshot.routes);
    if snapshot.routes.len() != snapshot.results.len() {
        return Err(format!(
            "backend returned {} results for {} routes",
            snapshot.results.len(),
            snapshot.routes.len()
        ));
    }
    let mut out = Vec::new();
    for (summary, result) in snapshot.routes.into_iter().zip(snapshot.results) {
        if result.route_id != summary.route_id {
            return Err(format!(
                "backend returned route {} for requested route {}",
                result.route_id, summary.route_id
            ));
        }
        out.push(RouteEntry {
            route_id: summary.route_id,
            label: summary.label,
            result,
        });
    }
    Ok((out, synthetic))
}

/// Screen body. `synthetic` shows the SYNTHETIC SAMPLE DATA banner.
#[component]
pub fn AppView(entries: Vec<RouteEntry>, synthetic: bool, error: Option<String>) -> impl IntoView {
    let (selected, set_selected) = signal(entries.first().map(|e| e.route_id.clone()));
    let list = entries.clone();
    let all = StoredValue::new(entries);
    let current = move || {
        let sel = selected.get()?;
        all.with_value(|v| {
            v.iter()
                .find(|e| e.route_id == sel)
                .map(|e| e.result.clone())
        })
    };
    view! {
        <header class="app-header">
            <h1>"CablePath AV"</h1>
            <span class="muted" data-testid="engine-version">
                {move || current().map(|r| format!("Engine {}", r.engine_version))}
            </span>
        </header>
        {synthetic
            .then(|| view! { <p class="synthetic-banner" role="note">"SYNTHETIC SAMPLE DATA"</p> })}
        <main class="layout">
            {error.map(|e| view! { <p role="alert" class="blockers">{e}</p> })}
            <RouteList
                entries=list
                selected=selected.into()
                on_select=Callback::new(move |id| set_selected.set(Some(id)))
            />
            {move || match current() {
                Some(r) => view! { <Breakdown result=r /> }.into_any(),
                None => view! { <section class="panel"></section> }.into_any(),
            }}
            {move || {
                let f = current().map(|r| r.findings).unwrap_or_default();
                view! { <FindingsPanel findings=f /> }
            }}
        </main>
    }
}

/// Browser/demo build: the committed synthetic fixtures.
#[cfg(all(feature = "demo", not(feature = "tauri")))]
#[component]
pub fn App() -> impl IntoView {
    match crate::api::fixture_results() {
        Ok(results) => {
            let entries = results
                .into_iter()
                .map(|r| RouteEntry {
                    route_id: r.route_id.clone(),
                    label: r.route_id.clone(),
                    result: r,
                })
                .collect();
            view! { <AppView entries=entries synthetic=true error=None /> }.into_any()
        }
        Err(e) => view! { <AppView entries=Vec::new() synthetic=false error=Some(e) /> }.into_any(),
    }
}

/// Tauri build: every value comes from the backend over `invoke`.
#[cfg(feature = "tauri")]
#[component]
pub fn App() -> impl IntoView {
    type Loaded = Result<(Vec<RouteEntry>, bool), String>;
    let state: RwSignal<Option<Loaded>> = RwSignal::new(None);
    let path = RwSignal::new(String::new());
    let active: RwSignal<Option<String>> = RwSignal::new(None);
    let toolbar_error: RwSignal<Option<String>> = RwSignal::new(None);
    let busy = RwSignal::new(true);
    leptos::task::spawn_local(async move {
        let loaded = crate::api::project_snapshot()
            .await
            .and_then(entries_from_snapshot);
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
                .and_then(entries_from_snapshot);
            match result {
                Ok(loaded) => {
                    toolbar_error.set(None);
                    active.set(Some(typed));
                    state.set(Some(Ok(loaded)));
                }
                Err(e) => toolbar_error.set(Some(e)),
            }
            busy.set(false);
        });
    });
    view! {
        <ProjectToolbar
            available=true
            path=path
            active_path=active.into()
            error=toolbar_error.into()
            busy=busy.into()
            on_action=on_action
        />
        {move || match state.get() {
            None => view! { <p class="muted" role="status">"Loading routes..."</p> }.into_any(),
            Some(Ok((entries, synthetic))) => {
                view! { <AppView entries=entries synthetic=synthetic error=None /> }.into_any()
            }
            Some(Err(e)) => {
                view! { <AppView entries=Vec::new() synthetic=false error=Some(e) /> }.into_any()
            }
        }}
    }
}

/// Neither `demo` nor `tauri`: there is no data source, so say so.
#[cfg(not(any(feature = "demo", feature = "tauri")))]
#[component]
pub fn App() -> impl IntoView {
    view! { <AppView entries=Vec::new() synthetic=false error=Some("No data source compiled in (enable feature `demo` or `tauri`).".to_string()) /> }
}
