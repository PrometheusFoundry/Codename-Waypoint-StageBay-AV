//! Production history screens (ideas phase 4): the project activity
//! timeline, the compare-and-restore view of one record, and the production
//! package. Each is a pure view over what the backend returned plus callbacks;
//! a restore only appends a new revision (history is kept), shows the
//! departments it may affect first, and is refused by the core, not the page,
//! when the person has no right to write the record. Rights are enforced by
//! the application, not by cryptography.

use crate::i18n::tr;
use cablepath_app_dto::showfile::*;
use leptos::prelude::*;

/// Words for a kind of timeline event; an unknown kind is shown as it is.
pub fn event_kind_label(kind: &str) -> String {
    match kind {
        "revision" => tr("R\u{e9}vision"),
        "change" => tr("Changement"),
        "acknowledged" => tr("Pris en compte"),
        "grant" => tr("Droit accord\u{e9}"),
        "revoke" => tr("Droit retir\u{e9}"),
        "conflict" => tr("Conflit"),
        "conflict_resolved" => tr("Conflit r\u{e9}solu"),
        "document" => tr("Document"),
        _ => return kind.to_string(),
    }
    .to_string()
}

/// Kinds the timeline filter offers, in this order.
pub const EVENT_KINDS: [&str; 8] = [
    "revision",
    "change",
    "acknowledged",
    "grant",
    "revoke",
    "conflict",
    "conflict_resolved",
    "document",
];

/// Events whose subject is a record, so its history can be opened.
pub fn has_history(kind: &str) -> bool {
    matches!(
        kind,
        "revision" | "change" | "acknowledged" | "conflict" | "conflict_resolved"
    )
}

/// "Version 3".
pub fn version_text(revision: i64) -> String {
    format!("{} {revision}", tr("Version"))
}

/// Name of a generated document by its key; an unknown key is shown as it is.
pub fn doc_name(key: &str) -> String {
    match key {
        "documentation" => tr("Documentation (baies, liste IP, liste mat\u{e9}riel)").to_string(),
        _ => key.to_string(),
    }
}

/// A byte count for a table: "812 o", "4.2 Ko", "1.3 Mo".
pub fn size_text(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} o")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} Ko", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} Mo", bytes as f64 / 1048576.0)
    }
}

/// The activity timeline with its filters. `departments` are (id, name).
#[component]
pub fn ActivityView(
    events: Signal<Vec<ActivityEventDto>>,
    /// Records someone says they are working on now (advisory).
    checkouts: Signal<Vec<CheckoutDto>>,
    departments: Vec<(String, String)>,
    kind: RwSignal<String>,
    dept: RwSignal<String>,
    actor: RwSignal<String>,
    #[prop(into)] error: Signal<Option<String>>,
    on_reload: Callback<()>,
    /// A record id whose history to open.
    on_history: Callback<String>,
) -> impl IntoView {
    let kind_opts: Vec<_> = EVENT_KINDS
        .iter()
        .map(|k| view! { <option value=*k>{event_kind_label(k)}</option> })
        .collect();
    let dept_opts: Vec<_> = departments
        .into_iter()
        .map(|(id, name)| view! { <option value=id>{name}</option> })
        .collect();
    let rows = move || {
        let ev = events.get();
        if ev.is_empty() {
            return view! {
                <tr><td colspan="6" class="muted" data-testid="activity-empty">
                    {tr("Aucune activit\u{e9} pour ce filtre.")}
                </td></tr>
            }
            .into_any();
        }
        ev.into_iter()
            .map(|e| {
                let subject = e.subject.clone();
                let open = has_history(&e.kind);
                let k = e.kind.clone();
                view! {
                    <tr data-testid="activity-row" data-kind=k.clone()>
                        <td class="mono">{e.at.clone()}</td>
                        <td>{event_kind_label(&k)}</td>
                        <td>{e.actor.clone()}</td>
                        <td>{e.dept.clone().unwrap_or_default()}</td>
                        <td>{
                            if open {
                                let s = subject.clone();
                                view! {
                                    <button type="button" class="link" data-testid="activity-history"
                                        on:click=move |_| on_history.run(s.clone())>{subject.clone()}</button>
                                }.into_any()
                            } else {
                                view! { <span>{subject.clone()}</span> }.into_any()
                            }
                        }</td>
                        <td>{e.detail.clone()}</td>
                    </tr>
                }
            })
            .collect_view()
            .into_any()
    };
    let held = move || {
        let c = checkouts.get();
        (!c.is_empty()).then(|| {
            let rows = c
                .into_iter()
                .map(|x| {
                    let id = x.record_id.clone();
                    view! {
                        <tr data-testid="checkout-row">
                            <td><button type="button" class="link" on:click=move |_| on_history.run(id.clone())>{x.record_id.clone()}</button></td>
                            <td>{x.person.clone()}</td><td class="mono">{x.at.clone()}</td><td>{x.note.clone()}</td>
                        </tr>
                    }
                })
                .collect_view();
            view! {
                <section data-testid="checkouts">
                    <h4>{tr("En cours de travail")}</h4>
                    <table class="table">
                        <thead><tr><th>{tr("Objet")}</th><th>{tr("Personne")}</th><th>{tr("Date")}</th><th>{tr("Note")}</th></tr></thead>
                        <tbody>{rows}</tbody>
                    </table>
                    <p class="muted">{tr("Indicatif : cela ne bloque personne, cela dit aux autres de demander d\u{2019}abord.")}</p>
                </section>
            }
        })
    };
    view! {
        <div class="split-main" data-testid="prod-activity">
            {held}
            <div class="btn-row">
                <label>{tr("Type")}
                    <select class="field" data-testid="activity-kind"
                        prop:value=move || kind.get()
                        on:change=move |e| { kind.set(event_target_value(&e)); on_reload.run(()) }>
                        <option value="">{tr("Tous")}</option>
                        {kind_opts}
                    </select>
                </label>
                <label>{tr("D\u{e9}partement")}
                    <select class="field" data-testid="activity-dept"
                        prop:value=move || dept.get()
                        on:change=move |e| { dept.set(event_target_value(&e)); on_reload.run(()) }>
                        <option value="">{tr("Tous")}</option>
                        {dept_opts}
                    </select>
                </label>
                <label>{tr("Personne")}
                    <input class="field" data-testid="activity-actor"
                        prop:value=move || actor.get()
                        on:input=move |e| actor.set(event_target_value(&e))
                        on:change=move |_| on_reload.run(()) />
                </label>
            </div>
            {move || error.get().map(|e| view! { <p class="error" role="alert" data-testid="activity-error">{e}</p> })}
            <table class="table">
                <thead><tr>
                    <th>{tr("Date")}</th><th>{tr("Type")}</th><th>{tr("Personne")}</th>
                    <th>{tr("D\u{e9}partement")}</th><th>{tr("Objet")}</th><th>{tr("D\u{e9}tail")}</th>
                </tr></thead>
                <tbody>{rows}</tbody>
            </table>
            <p class="muted">{tr("Lecture seule : la liste vient des enregistrements du projet. Ce que l\u{2019}application n\u{2019}enregistre pas encore n\u{2019}y figure pas.")}</p>
        </div>
    }
}

/// Compare and restore one record. `picked` is the older revision the
/// operator chose to compare with the current one; `preview` is what
/// restoring it would do (and whether `person` may).
#[component]
pub fn HistoryView(
    record_id: String,
    revisions: Signal<Vec<RevisionDto>>,
    picked: RwSignal<Option<i64>>,
    diff: Signal<Vec<FieldDiffDto>>,
    preview: Signal<Option<RevertPreviewDto>>,
    note: RwSignal<String>,
    /// Who holds the record now, if anyone, and who is using the screen.
    checkout: Signal<Option<CheckoutDto>>,
    person: Signal<String>,
    /// Note for "I am working on this".
    on_check_out: Callback<String>,
    on_check_in: Callback<()>,
    /// Reason for taking it from its holder.
    on_take_over: Callback<String>,
    #[prop(into)] error: Signal<Option<String>>,
    #[prop(into)] message: Signal<Option<String>>,
    on_pick: Callback<i64>,
    /// Restore the picked revision with the note.
    on_restore: Callback<()>,
    on_close: Callback<()>,
) -> impl IntoView {
    let confirming = RwSignal::new(false);
    let co_text = RwSignal::new(String::new());
    let checkout_block = move || {
        let me = person.get();
        let body = match checkout.get() {
            None => view! {
                <div class="btn-row">
                    <input class="field" data-testid="checkout-note" placeholder=tr("Note (facultatif)")
                        prop:value=move || co_text.get() on:input=move |e| co_text.set(event_target_value(&e)) />
                    <button type="button" class="btn" data-testid="checkout-out"
                        on:click=move |_| on_check_out.run(co_text.get_untracked())>{tr("Je travaille dessus")}</button>
                </div>
            }.into_any(),
            Some(c) if !me.is_empty() && c.person == me => view! {
                <div class="btn-row">
                    <span data-testid="checkout-mine">{tr("Vous avez cet objet depuis")}" "{c.at.clone()}</span>
                    <button type="button" class="btn" data-testid="checkout-in"
                        on:click=move |_| on_check_in.run(())>{tr("Le rendre")}</button>
                </div>
            }.into_any(),
            Some(c) => view! {
                <div class="btn-row">
                    <span data-testid="checkout-other">{tr("Quelqu\u{2019}un travaille dessus :")}" "{c.person.clone()}" \u{b7} "{c.at.clone()}" "{c.note.clone()}</span>
                    <input class="field" data-testid="checkout-reason" placeholder=tr("Raison")
                        prop:value=move || co_text.get() on:input=move |e| co_text.set(event_target_value(&e)) />
                    <button type="button" class="btn" data-testid="checkout-take"
                        disabled=move || co_text.get().trim().is_empty()
                        on:click=move |_| on_take_over.run(co_text.get_untracked())>{tr("Reprendre")}</button>
                </div>
            }.into_any(),
        };
        view! {
            <section data-testid="checkout-block">
                {body}
                <p class="muted">{tr("Indicatif : cela ne bloque personne, cela dit aux autres de demander d\u{2019}abord.")}</p>
            </section>
        }
    };
    let rev_rows = move || {
        let revs = revisions.get();
        let latest = revs.last().map(|r| r.revision);
        revs.into_iter()
            .rev()
            .map(|r| {
                let n = r.revision;
                let is_latest = Some(n) == latest;
                let label = version_text(n);
                view! {
                    <tr data-testid="history-row" aria-selected=move || (picked.get() == Some(n)).then_some("true")>
                        <td>{label}{is_latest.then(|| view! { <span class="chip mini">{tr("actuelle")}</span> })}</td>
                        <td class="mono">{r.at.clone()}</td>
                        <td>{r.actor.clone()}</td>
                        <td>{if r.deleted { tr("Supprim\u{e9}").to_string() } else { r.note.clone() }}</td>
                        <td>{
                            (!is_latest && !r.deleted).then(|| view! {
                                <button type="button" class="btn" data-testid="history-pick"
                                    on:click=move |_| { confirming.set(false); on_pick.run(n) }>{tr("Comparer")}</button>
                            })
                        }</td>
                    </tr>
                }
            })
            .collect_view()
    };
    let diff_block = move || {
        let p = picked.get()?;
        let d = diff.get();
        let body = if d.is_empty() {
            view! { <p class="muted" data-testid="history-nodiff">{tr("Aucune diff\u{e9}rence de champ avec la version actuelle.")}</p> }.into_any()
        } else {
            let rows = d
                .into_iter()
                .map(|f| {
                    view! {
                        <tr data-testid="history-diff">
                            <td>{f.field}</td>
                            <td class="mono">{f.from.unwrap_or_else(|| "\u{2014}".into())}</td>
                            <td class="mono">{f.to.unwrap_or_else(|| "\u{2014}".into())}</td>
                        </tr>
                    }
                })
                .collect_view();
            view! {
                <table class="table">
                    <thead><tr>
                        <th>{tr("Champ")}</th><th>{version_text(p)}</th><th>{tr("Actuelle")}</th>
                    </tr></thead>
                    <tbody>{rows}</tbody>
                </table>
            }
            .into_any()
        };
        Some(body)
    };
    let preview_block = move || {
        let p = preview.get()?;
        let depts = if p.departments.is_empty() {
            view! { <p class="muted" data-testid="history-nodepts">{tr("Aucun d\u{e9}partement touch\u{e9} d\u{2019}apr\u{e8}s les r\u{e8}gles du projet.")}</p> }.into_any()
        } else {
            let items = p
                .departments
                .iter()
                .map(|d| view! { <li>{d.clone()}</li> })
                .collect_view();
            view! {
                <div data-testid="history-depts">
                    <p>{tr("Ces d\u{e9}partements recevront un avis (rien n\u{2019}est suppos\u{e9} r\u{e9}gl\u{e9} tant qu\u{2019}ils ne l\u{2019}ont pas pris en compte) :")}</p>
                    <ul>{items}</ul>
                </div>
            }
            .into_any()
        };
        let lines = (!p.impact_lines.is_empty()).then(|| {
            let items = p
                .impact_lines
                .iter()
                .map(|l| view! { <li class="mono">{l.clone()}</li> })
                .collect_view();
            view! { <ul data-testid="history-impact">{items}</ul> }
        });
        let allowed = p.allowed;
        let denied = p.denied_reason.clone();
        Some(view! {
            <section class="card" data-testid="history-preview">
                <h4>{p.label.clone()}</h4>
                {depts}
                {lines}
                {denied.map(|d| view! { <p class="error" role="alert" data-testid="history-denied">{d}</p> })}
                <label class="wide">{tr("Note (facultatif)")}
                    <input class="field" data-testid="history-note"
                        prop:value=move || note.get() on:input=move |e| note.set(event_target_value(&e)) />
                </label>
                {move || if confirming.get() {
                    view! {
                        <div class="btn-row">
                            <button type="button" class="btn primary" data-testid="history-confirm"
                                on:click=move |_| { confirming.set(false); on_restore.run(()) }>{tr("Confirmer la restauration")}</button>
                            <button type="button" class="btn" on:click=move |_| confirming.set(false)>{tr("Annuler")}</button>
                        </div>
                    }.into_any()
                } else {
                    view! {
                        <button type="button" class="btn primary" data-testid="history-restore"
                            disabled=!allowed
                            on:click=move |_| confirming.set(true)>{tr("Restaurer cette version")}</button>
                    }.into_any()
                }}
                <p class="muted">{tr("La restauration ajoute une nouvelle version ; l\u{2019}historique n\u{2019}est jamais effac\u{e9}.")}</p>
            </section>
        })
    };
    view! {
        <div class="split-main" data-testid="prod-history">
            <div class="btn-row">
                <h3 data-testid="history-title">{tr("Historique")}" : "{record_id}</h3>
                <span class="spacer"></span>
                <button type="button" class="btn" data-testid="history-close" on:click=move |_| on_close.run(())>{tr("Retour \u{e0} l\u{2019}activit\u{e9}")}</button>
            </div>
            {checkout_block}
            {move || error.get().map(|e| view! { <p class="error" role="alert" data-testid="history-error">{e}</p> })}
            {move || message.get().map(|m| view! { <p class="muted" role="status" data-testid="history-message">{m}</p> })}
            <table class="table">
                <thead><tr>
                    <th>{tr("Version")}</th><th>{tr("Date")}</th><th>{tr("Personne")}</th><th>{tr("Note")}</th><th></th>
                </tr></thead>
                <tbody>{rev_rows}</tbody>
            </table>
            {diff_block}
            {preview_block}
        </div>
    }
}

/// The production package: one button, then what went in and what could not.
#[component]
pub fn PackageView(
    report: Signal<Option<PackageReportDto>>,
    /// Whether each generated document still matches the project data.
    docs: Signal<Vec<DocStateDto>>,
    #[prop(into)] busy: Signal<bool>,
    #[prop(into)] error: Signal<Option<String>>,
    on_produce: Callback<()>,
) -> impl IntoView {
    let result = move || {
        report.get().map(|r| {
            let inc: Vec<_> = r
                .included
                .iter()
                .map(|f| {
                    let short: String = f.sha256.chars().take(12).collect();
                    view! {
                        <tr data-testid="package-file">
                            <td>{f.document.clone()}</td><td>{f.file.clone()}</td>
                            <td>{size_text(f.bytes)}</td><td class="mono">{short}</td>
                        </tr>
                    }
                })
                .collect();
            let skipped = (!r.skipped.is_empty()).then(|| {
                let rows: Vec<_> = r
                    .skipped
                    .iter()
                    .map(|s| view! { <tr data-testid="package-skipped"><td>{s.document.clone()}</td><td>{s.reason.clone()}</td></tr> })
                    .collect();
                view! {
                    <h4>{tr("Non produits")}</h4>
                    <table class="table">
                        <thead><tr><th>{tr("Document")}</th><th>{tr("Raison")}</th></tr></thead>
                        <tbody>{rows}</tbody>
                    </table>
                }
            });
            view! {
                <div data-testid="package-result">
                    <p data-testid="package-folder">{tr("Dossier")}" : "<span class="mono">{r.folder.clone()}</span>
                        " \u{b7} "{tr("r\u{e9}vision")}" "{r.revision.clone()}</p>
                    <table class="table">
                        <thead><tr><th>{tr("Document")}</th><th>{tr("Fichier")}</th><th>{tr("Taille")}</th><th>"SHA-256"</th></tr></thead>
                        <tbody>{inc}</tbody>
                    </table>
                    {skipped}
                </div>
            }
        })
    };
    let doc_rows = move || {
        docs.get()
            .into_iter()
            .map(|d| {
                let (label, cls) = match d.state.as_str() {
                    "current" => (tr("\u{c0} jour"), "chip mini"),
                    "stale" => (
                        tr("P\u{e9}rim\u{e9} : les donn\u{e9}es ont chang\u{e9}"),
                        "chip mini warn",
                    ),
                    _ => (tr("Jamais g\u{e9}n\u{e9}r\u{e9}"), "chip mini"),
                };
                view! {
                    <tr data-testid="doc-state" data-state=d.state.clone()>
                        <td>{doc_name(&d.document)}</td>
                        <td>{d.revision.clone().unwrap_or_else(|| "\u{2014}".into())}</td>
                        <td><span class=cls>{label}</span></td>
                    </tr>
                }
            })
            .collect_view()
    };
    view! {
        <div class="split-main" data-testid="prod-package">
            <table class="table">
                <thead><tr><th>{tr("Document")}</th><th>{tr("R\u{e9}vision")}</th><th>{tr("\u{c9}tat")}</th></tr></thead>
                <tbody>{doc_rows}</tbody>
            </table>
            <p>{tr("Produit d\u{2019}un coup les documents que le projet peut g\u{e9}n\u{e9}rer maintenant, les copie dans un dossier et \u{e9}crit un manifeste avec la taille et l\u{2019}empreinte de chaque fichier. Un document sans donn\u{e9}es est list\u{e9} comme non produit, jamais invent\u{e9}.")}</p>
            <div class="btn-row">
                <button type="button" class="btn primary" data-testid="package-produce"
                    disabled=move || busy.get()
                    on:click=move |_| on_produce.run(())>{tr("Produire le paquet")}</button>
            </div>
            {move || error.get().map(|e| view! { <p class="error" role="alert" data-testid="package-error">{e}</p> })}
            {result}
        </div>
    }
}

/// The three screens wired to the desktop backend. In the browser demo
/// there is no backend and the page says so.
#[cfg(feature = "tauri")]
pub mod connected {
    use super::*;
    use crate::api::sf_call;

    /// Timeline, and from a row the history of its record.
    #[component]
    pub fn ActivityPanel(
        person: RwSignal<String>,
        departments: Vec<(String, String)>,
    ) -> impl IntoView {
        let events: RwSignal<Vec<ActivityEventDto>> = RwSignal::new(Vec::new());
        let kind = RwSignal::new(String::new());
        let dept = RwSignal::new(String::new());
        let actor = RwSignal::new(String::new());
        let error: RwSignal<Option<String>> = RwSignal::new(None);
        let open: RwSignal<Option<String>> = RwSignal::new(None);
        let checkouts: RwSignal<Vec<CheckoutDto>> = RwSignal::new(Vec::new());

        let reload = move || {
            let p = person.get_untracked();
            {
                let p = p.clone();
                leptos::task::spawn_local(async move {
                    if let Ok(c) = sf_call::<Vec<CheckoutDto>>(
                        "sf_checkouts",
                        serde_json::json!({ "person": p }),
                    )
                    .await
                    {
                        checkouts.set(c);
                    }
                });
            }
            let opt = |s: String| (!s.trim().is_empty()).then_some(s);
            let filter = ActivityFilterDto {
                dept: opt(dept.get_untracked()),
                actor: opt(actor.get_untracked()),
                kind: opt(kind.get_untracked()),
                limit: Some(300),
            };
            leptos::task::spawn_local(async move {
                match sf_call::<Vec<ActivityEventDto>>(
                    "sf_activity",
                    serde_json::json!({ "person": p, "filter": filter }),
                )
                .await
                {
                    Ok(e) => {
                        events.set(e);
                        error.set(None);
                    }
                    Err(e) => error.set(Some(e)),
                }
            });
        };
        reload();
        view! {
            {move || match open.get() {
                Some(id) => view! { <HistoryPanel person=person record_id=id on_close=Callback::new(move |_| { open.set(None); reload() }) /> }.into_any(),
                None => view! {
                    <ActivityView events=events.into() checkouts=checkouts.into() departments=departments.clone() kind=kind dept=dept actor=actor
                        error=error on_reload=Callback::new(move |_| reload())
                        on_history=Callback::new(move |id: String| open.set(Some(id))) />
                }.into_any(),
            }}
        }
    }

    /// Revisions of one record, compare with the current one, restore.
    #[component]
    pub fn HistoryPanel(
        person: RwSignal<String>,
        record_id: String,
        on_close: Callback<()>,
    ) -> impl IntoView {
        let revisions: RwSignal<Vec<RevisionDto>> = RwSignal::new(Vec::new());
        let picked: RwSignal<Option<i64>> = RwSignal::new(None);
        let diff: RwSignal<Vec<FieldDiffDto>> = RwSignal::new(Vec::new());
        let preview: RwSignal<Option<RevertPreviewDto>> = RwSignal::new(None);
        let note = RwSignal::new(String::new());
        let error: RwSignal<Option<String>> = RwSignal::new(None);
        let message: RwSignal<Option<String>> = RwSignal::new(None);
        let checkout: RwSignal<Option<CheckoutDto>> = RwSignal::new(None);

        let id = StoredValue::new(record_id.clone());
        let load = move || {
            let p = person.get_untracked();
            let rid = id.get_value();
            {
                let (p, rid) = (p.clone(), rid.clone());
                leptos::task::spawn_local(async move {
                    if let Ok(c) = sf_call::<Option<CheckoutDto>>(
                        "sf_checkout_of",
                        serde_json::json!({ "person": p, "id": rid }),
                    )
                    .await
                    {
                        checkout.set(c);
                    }
                });
            }
            leptos::task::spawn_local(async move {
                match sf_call::<Vec<RevisionDto>>(
                    "sf_record_revisions",
                    serde_json::json!({ "person": p, "id": rid }),
                )
                .await
                {
                    Ok(r) => {
                        revisions.set(r);
                        error.set(None);
                    }
                    Err(e) => error.set(Some(e)),
                }
            });
        };
        load();
        let pick = move |n: i64| {
            let p = person.get_untracked();
            let rid = id.get_value();
            let cur = revisions
                .with_untracked(|r| r.last().map(|x| x.revision))
                .unwrap_or(n);
            picked.set(Some(n));
            message.set(None);
            leptos::task::spawn_local(async move {
                let d = sf_call::<Vec<FieldDiffDto>>(
                    "sf_diff_revisions",
                    serde_json::json!({ "person": p, "id": rid, "a": n, "b": cur }),
                )
                .await;
                let pv = sf_call::<RevertPreviewDto>(
                    "sf_preview_revert",
                    serde_json::json!({ "person": p, "id": rid, "toRevision": n }),
                )
                .await;
                match (d, pv) {
                    (Ok(d), Ok(pv)) => {
                        diff.set(d);
                        preview.set(Some(pv));
                        error.set(None);
                    }
                    (Err(e), _) | (_, Err(e)) => error.set(Some(e)),
                }
            });
        };
        let restore = move || {
            let Some(n) = picked.get_untracked() else {
                return;
            };
            let p = person.get_untracked();
            let rid = id.get_value();
            let nt = note.get_untracked();
            leptos::task::spawn_local(async move {
                match sf_call::<i64>(
                    "sf_revert_record",
                    serde_json::json!({ "person": p, "id": rid, "toRevision": n, "note": nt }),
                )
                .await
                {
                    Ok(new) => {
                        message.set(Some(format!(
                            "{} {new}",
                            tr("Nouvelle version cr\u{e9}\u{e9}e :")
                        )));
                        picked.set(None);
                        preview.set(None);
                        diff.set(Vec::new());
                        note.set(String::new());
                        error.set(None);
                        load();
                    }
                    Err(e) => error.set(Some(e)),
                }
            });
        };
        let co = move |cmd: &'static str, extra: serde_json::Value| {
            let p = person.get_untracked();
            let rid = id.get_value();
            leptos::task::spawn_local(async move {
                let mut args = serde_json::json!({ "person": p, "id": rid });
                if let (Some(a), Some(e)) = (args.as_object_mut(), extra.as_object()) {
                    a.extend(e.clone());
                }
                match sf_call::<serde_json::Value>(cmd, args).await {
                    Ok(_) => {
                        error.set(None);
                        load();
                    }
                    Err(e) => error.set(Some(e)),
                }
            });
        };
        view! {
            <HistoryView record_id=record_id revisions=revisions.into() picked=picked diff=diff.into()
                preview=preview.into() note=note error=error message=message
                checkout=checkout.into() person=Signal::derive(move || person.get())
                on_check_out=Callback::new(move |n: String| co("sf_check_out", serde_json::json!({ "note": n })))
                on_check_in=Callback::new(move |_| co("sf_check_in", serde_json::json!({})))
                on_take_over=Callback::new(move |r: String| co("sf_take_over", serde_json::json!({ "reason": r })))
                on_pick=Callback::new(move |n| pick(n)) on_restore=Callback::new(move |_| restore())
                on_close=on_close />
        }
    }

    /// The production package button.
    #[component]
    pub fn PackagePanel() -> impl IntoView {
        let report: RwSignal<Option<PackageReportDto>> = RwSignal::new(None);
        let docs: RwSignal<Vec<DocStateDto>> = RwSignal::new(Vec::new());
        let busy = RwSignal::new(false);
        let error: RwSignal<Option<String>> = RwSignal::new(None);
        let load_docs = move || {
            leptos::task::spawn_local(async move {
                match sf_call::<Vec<DocStateDto>>("ws_document_states", serde_json::json!({})).await
                {
                    Ok(d) => docs.set(d),
                    Err(e) => error.set(Some(e)),
                }
            });
        };
        load_docs();
        view! {
            <PackageView report=report.into() docs=docs.into() busy=busy error=error
                on_produce=Callback::new(move |_| {
                    if busy.get_untracked() { return; }
                    busy.set(true);
                    leptos::task::spawn_local(async move {
                        match sf_call::<PackageReportDto>("ws_produce_package", serde_json::json!({})).await {
                            Ok(r) => { report.set(Some(r)); error.set(None); load_docs(); }
                            Err(e) => error.set(Some(e)),
                        }
                        busy.set(false);
                    });
                }) />
        }
    }
}
