use crate::findings::{severity_name, sort_findings};
use crate::format::format_metres;
use cablepath_app_dto::{
    CalculationResultDto, ContributionSourceDto, FindingDto, SeverityDto, StockSelectionDto,
};
use leptos::prelude::*;

#[component]
pub fn RouteList(
    results: Vec<CalculationResultDto>,
    selected: Signal<Option<String>>,
    on_select: Callback<String>,
) -> impl IntoView {
    let items = results
        .into_iter()
        .map(|r| {
            let id = r.route_id.clone();
            let id2 = r.route_id.clone();
            let (cls, label) = if r.resolved {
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
                        <span>{r.route_id.clone()}</span>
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
    let stock_unresolved = matches!(result.stock, StockSelectionDto::Unresolved);
    let needs_blockers = result.required_length_um.is_none()
        || result.measured_path_um.is_none()
        || stock_unresolved;
    let rows = result
        .contributions
        .iter()
        .map(|c| {
            let src = match &c.source {
                ContributionSourceDto::Segment { source, .. } => source.clone(),
                ContributionSourceDto::Rule { kind, revision, .. } => {
                    format!("{kind:?} r{revision}")
                }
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
    let blockers = (needs_blockers && !blocking.is_empty()).then(|| {
        let items = blocking
            .iter()
            .map(|f| {
                view! { <li><code>{f.code.clone()}</code>" "{f.subject.clone()}": "{f.message.clone()}</li> }
            })
            .collect_view();
        view! {
            <div role="alert" class="blockers">
                <h3>"Blocking findings"</h3>
                <ul>{items}</ul>
            </div>
        }
    });
    view! {
        <section aria-label="Calculation" class="panel">
            <h2>"Route "{result.route_id.clone()}</h2>
            <ol class="contributions">{rows}</ol>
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

#[component]
pub fn App() -> impl IntoView {
    let loaded = crate::api::fixture_results();
    let (results, error) = match loaded {
        Ok(r) => (r, None),
        Err(e) => (Vec::new(), Some(e)),
    };
    let (selected, set_selected) = signal(results.first().map(|r| r.route_id.clone()));
    let all = StoredValue::new(results.clone());
    let current = move || {
        let sel = selected.get()?;
        all.with_value(|v| v.iter().find(|r| r.route_id == sel).cloned())
    };
    view! {
        <main class="layout">
            {error.map(|e| view! { <p role="alert">{e}</p> })}
            <RouteList
                results=results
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
