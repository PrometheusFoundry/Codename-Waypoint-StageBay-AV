//! Equipment checks page: compatibility findings (rack and port-level ones
//! included) worst first, and what sits downstream of each device. Read-only.
//! Reviewed exceptions and review marks are not stored yet, so none are
//! shown as accepted or cleared; the page says so.

use crate::i18n::tr;
use cablepath_app_dto::checks::*;
use leptos::prelude::*;

/// Words for a severity code; an unknown code is shown as it is.
pub fn severity_label(code: &str) -> String {
    match code {
        "error" => tr("Erreur"),
        "warning" => tr("Avertissement"),
        "information" => tr("Information"),
        "accepted" => tr("Accept\u{e9}"),
        _ => return code.to_string(),
    }
    .to_string()
}

/// Count of findings with this severity code.
pub fn count_of(d: &ChecksDto, code: &str) -> usize {
    d.findings.iter().filter(|f| f.severity == code).count()
}

#[component]
pub fn ChecksView(
    data: Signal<Option<ChecksDto>>,
    #[prop(into)] error: Signal<Option<String>>,
    on_reload: Callback<()>,
) -> impl IntoView {
    let body = move || {
        let Some(d) = data.get() else {
            return view! { <p class="muted" data-testid="checks-loading">{tr("Lecture\u{2026}")}</p> }.into_any();
        };
        let summary = format!(
            "{} {} \u{b7} {} {} \u{b7} {} {}",
            d.devices,
            tr("appareils"),
            d.patches,
            tr("patchs"),
            d.findings.len(),
            tr("constats"),
        );
        let findings = if d.findings.is_empty() {
            view! { <tr><td colspan="5" class="muted" data-testid="checks-none">{tr("Aucun constat.")}</td></tr> }.into_any()
        } else {
            d.findings
                .iter()
                .map(|f| {
                    let by = f
                        .accepted_by
                        .as_ref()
                        .map(|r| format!("{r}: {}", f.reason.clone().unwrap_or_default()))
                        .unwrap_or_default();
                    view! {
                        <tr data-testid="checks-finding" data-severity=f.severity.clone()>
                            <td>{severity_label(&f.severity)}</td>
                            <td class="mono">{format!("{} v{}", f.rule_id, f.rule_version)}</td>
                            <td class="mono">{f.subject.clone()}</td>
                            <td>{f.message.clone()}</td>
                            <td>{by}</td>
                        </tr>
                    }
                })
                .collect_view()
                .into_any()
        };
        let deps = if d.dependencies.is_empty() {
            view! { <p class="muted" data-testid="checks-nodeps">{tr("Aucun appareil n\u{2019}a encore de patch, de c\u{e2}ble ou de baie.")}</p> }.into_any()
        } else {
            let rows = d
                .dependencies
                .iter()
                .map(|x| {
                    let items = x.downstream.iter().map(|l| view! { <li>{l.clone()}</li> }).collect_view();
                    view! {
                        <tr data-testid="checks-dep">
                            <td>{x.device_name.clone()}<span class="muted mono">{format!(" ({})", x.device_id)}</span></td>
                            <td><ul>{items}</ul></td>
                        </tr>
                    }
                })
                .collect_view();
            view! {
                <table class="table">
                    <thead><tr><th>{tr("Appareil")}</th><th>{tr("Touch\u{e9} si on le change")}</th></tr></thead>
                    <tbody>{rows}</tbody>
                </table>
            }
            .into_any()
        };
        view! {
            <p data-testid="checks-summary">{summary}" \u{b7} "{tr("r\u{e8}gles")}" "<span class="mono">{d.ruleset.clone()}</span></p>
            <p class="muted" data-testid="checks-counts">{format!(
                "{} {} \u{b7} {} {} \u{b7} {} {}",
                count_of(&d, "error"), tr("erreurs"),
                count_of(&d, "warning"), tr("avertissements"),
                count_of(&d, "information"), tr("informations"),
            )}</p>
            <table class="table">
                <thead><tr>
                    <th>{tr("Gravit\u{e9}")}</th><th>{tr("R\u{e8}gle")}</th><th>{tr("Objet")}</th>
                    <th>{tr("Constat")}</th><th>{tr("Accept\u{e9} par")}</th>
                </tr></thead>
                <tbody>{findings}</tbody>
            </table>
            <h4>{tr("Ce qui d\u{e9}pend de chaque appareil")}</h4>
            {deps}
            <p class="muted">{tr("Lecture seule. Les exceptions valid\u{e9}es et les marques de r\u{e9}vision ne sont pas encore enregistr\u{e9}es : aucun constat n\u{2019}est donc marqu\u{e9} comme accept\u{e9} ou r\u{e9}gl\u{e9}.")}</p>
        }
        .into_any()
    };
    view! {
        <div class="page" data-testid="section-checks">
            <div class="page-head">
                <h2>{tr("V\u{e9}rifications de l\u{2019}\u{e9}quipement")}</h2>
                <button type="button" class="btn" data-testid="checks-reload" on:click=move |_| on_reload.run(())>{tr("Actualiser")}</button>
            </div>
            {move || error.get().map(|e| view! { <p class="error" role="alert" data-testid="checks-error">{e}</p> })}
            {body}
        </div>
    }
}

/// The page as the shell shows it. The checks read the open project, so
/// with none open it says so; the browser demo has no backend.
#[component]
pub fn ChecksSection(open: Signal<bool>) -> impl IntoView {
    view! {
        {move || if !open.get() {
            view! {
                <div class="page" data-testid="section-checks">
                    <div class="page-head"><h2>{tr("V\u{e9}rifications de l\u{2019}\u{e9}quipement")}</h2></div>
                    <crate::components::NeedProject text=tr("Ouvrez un projet pour v\u{e9}rifier son \u{e9}quipement.") testid="checks-no-project" />
                </div>
            }.into_any()
        } else {
            connected().into_any()
        }}
    }
}

#[cfg(feature = "tauri")]
fn connected() -> impl IntoView {
    let data: RwSignal<Option<ChecksDto>> = RwSignal::new(None);
    let error: RwSignal<Option<String>> = RwSignal::new(None);
    let load = move || {
        leptos::task::spawn_local(async move {
            match crate::api::sf_call::<ChecksDto>("ws_equipment_checks", serde_json::json!({}))
                .await
            {
                Ok(d) => {
                    data.set(Some(d));
                    error.set(None);
                }
                Err(e) => error.set(Some(e)),
            }
        });
    };
    load();
    view! { <ChecksView data=data.into() error=error on_reload=Callback::new(move |_| load()) /> }
}

#[cfg(not(feature = "tauri"))]
fn connected() -> impl IntoView {
    view! {
        <div class="page" data-testid="section-checks">
            <div class="page-head"><h2>{tr("V\u{e9}rifications de l\u{2019}\u{e9}quipement")}</h2></div>
            <p class="muted" data-testid="checks-desktop-only">{tr("Les v\u{e9}rifications sont disponibles dans l\u{2019}application de bureau.")}</p>
        </div>
    }
}
