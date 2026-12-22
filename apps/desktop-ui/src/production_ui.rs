//! Production workspace (ADR-0010): the Master dashboard, department
//! workspaces, the change inbox with acknowledge, and report export of the
//! unified show file.
//!
//! This page shows what the backend returns and sends the operator's actions
//! back. It decides nothing: rights are enforced by the app core (a refusal
//! arrives as a French message and is shown as is), and a change only flags
//! possible impact: a department has accounted for it only when someone there
//! has acknowledged it. Rights are enforced by the application, not by
//! cryptography; the page says so.

use crate::i18n::tr;
use cablepath_app_dto::showfile::*;
use leptos::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Master,
    Departments,
    Changes,
    Reports,
}

/// A department's name in the interface language; `None` is the Master.
pub fn dept_label(state: &ShowFileStateDto, id: &Option<String>) -> String {
    match id {
        None => tr("Ma\u{ee}tre").to_string(),
        Some(i) => state
            .departments
            .iter()
            .find(|d| &d.id == i)
            .map(|d| match crate::i18n::current() {
                crate::i18n::Lang::Fr => d.name_fr.clone(),
                crate::i18n::Lang::En => d.name_en.clone(),
            })
            .unwrap_or_else(|| i.clone()),
    }
}

/// Words for a notice status (`open`, `acknowledged`, `no_impact`).
pub fn status_label(s: &str) -> &'static str {
    match s {
        "open" => tr("Ouvert"),
        "acknowledged" => tr("Pris en compte"),
        "no_impact" => tr("Aucun impact"),
        _ => tr("Inconnu"),
    }
}

/// Open notices of a department in the inbox summary.
pub fn open_of(inbox: &ChangeInboxDto, dept: &str) -> i64 {
    inbox
        .by_department
        .iter()
        .find(|c| c.key.as_deref() == Some(dept))
        .map(|c| c.count)
        .unwrap_or(0)
}

/// Live records owned by `owner` (`None` = Master).
pub fn live_of(state: &ShowFileStateDto, owner: &Option<String>) -> i64 {
    state
        .summary
        .by_department
        .iter()
        .find(|c| &c.key == owner)
        .map(|c| c.count)
        .unwrap_or(0)
}

/// Drawing plans and layers are records of these kinds (ADR-0010 phase 5).
pub fn is_plan_record(kind: &str) -> bool {
    matches!(kind, "drawing_plan" | "layer" | "layer_item")
}

#[component]
pub fn ProductionView(
    state: Signal<ShowFileStateDto>,
    inbox: Signal<ChangeInboxDto>,
    person: RwSignal<String>,
    #[prop(into)] error: Signal<Option<String>>,
    #[prop(into)] message: Signal<Option<String>>,
    on_refresh: Callback<()>,
    on_create: Callback<ShowInfoDto>,
    on_seed: Callback<()>,
    /// (notification id, outcome `acknowledged` or `no_impact`, note)
    on_ack: Callback<(i64, String, String)>,
    /// (department or `None` for the Master, format `csv`, `xlsx` or `pdf`)
    on_report: Callback<(Option<String>, String)>,
    /// The page shown first (the Master dashboard by default).
    #[prop(optional)]
    initial: Option<Tab>,
) -> impl IntoView {
    let tab = RwSignal::new(initial.unwrap_or(Tab::Master));
    let sel: RwSignal<Option<String>> = RwSignal::new(None);
    let note = RwSignal::new(String::new());
    let (n_name, n_num, n_client, n_venue) = (
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
    );
    let tab_btn = move |t: Tab, label: &'static str, id: &'static str| {
        view! {
            <button type="button" class="cw-tab" data-testid=id
                aria-current=move || (tab.get() == t).then_some("true")
                on:click=move |_| tab.set(t)>{label}</button>
        }
    };

    let body = move || {
        let st = state.get();
        if !st.has_master {
            return view! {
                <div class="panel" data-testid="prod-create">
                    <p class="muted">{tr("Ce projet n\u{2019}a pas encore de fichier de production ma\u{ee}tre.")}</p>
                    <div class="field-row">
                        <input class="input" placeholder=tr("Nom du spectacle") data-testid="prod-name"
                            prop:value=move || n_name.get() on:input=move |e| n_name.set(event_target_value(&e)) />
                        <input class="input" placeholder=tr("Num\u{e9}ro de projet")
                            prop:value=move || n_num.get() on:input=move |e| n_num.set(event_target_value(&e)) />
                        <input class="input" placeholder=tr("Client")
                            prop:value=move || n_client.get() on:input=move |e| n_client.set(event_target_value(&e)) />
                        <input class="input" placeholder=tr("Lieu")
                            prop:value=move || n_venue.get() on:input=move |e| n_venue.set(event_target_value(&e)) />
                        <button type="button" class="btn" data-testid="prod-create-btn"
                            on:click=move |_| on_create.run(ShowInfoDto {
                                name: n_name.get_untracked(),
                                project_number: n_num.get_untracked(),
                                client: n_client.get_untracked(),
                                venue: n_venue.get_untracked(),
                                status: "planning".into(),
                                revision: 0,
                            })>{tr("Cr\u{e9}er le fichier ma\u{ee}tre")}</button>
                    </div>
                </div>
            }
            .into_any();
        }
        match tab.get() {
            Tab::Master => master_tab(&st, &inbox.get(), on_seed).into_any(),
            Tab::Departments => departments_tab(&st, &inbox.get(), sel).into_any(),
            Tab::Changes => changes_tab(&st, &inbox.get(), note, on_ack).into_any(),
            Tab::Reports => reports_tab(&st, on_report).into_any(),
        }
    };

    view! {
        <div class="page" data-testid="section-production">
            <div class="page-head">
                <h2>{tr("Production")}</h2>
                <input class="input" placeholder=tr("Votre nom") data-testid="prod-person"
                    prop:value=move || person.get() on:input=move |e| person.set(event_target_value(&e)) />
                <button type="button" class="btn" data-testid="prod-refresh"
                    on:click=move |_| on_refresh.run(())>{tr("Actualiser")}</button>
            </div>
            <p class="muted" data-testid="prod-honesty">
                {tr("Les droits sont appliqu\u{e9}s par l\u{2019}application seulement : ce n\u{2019}est pas de la s\u{e9}curit\u{e9} cryptographique.")}
            </p>
            {move || error.get().map(|e| view! { <p role="alert" class="blockers app-error" data-testid="prod-error">{e}</p> })}
            {move || message.get().map(|m| view! { <p class="muted" data-testid="prod-message">{m}</p> })}
            <div class="cw-tabs">
                {tab_btn(Tab::Master, tr("Tableau de bord"), "prod-tab-master")}
                {tab_btn(Tab::Departments, tr("D\u{e9}partements"), "prod-tab-departments")}
                {tab_btn(Tab::Changes, tr("Changements"), "prod-tab-changes")}
                {tab_btn(Tab::Reports, tr("Rapports"), "prod-tab-reports")}
            </div>
            {body}
        </div>
    }
}

fn master_tab(
    st: &ShowFileStateDto,
    inbox: &ChangeInboxDto,
    on_seed: Callback<()>,
) -> impl IntoView {
    let info = st.info.clone().unwrap_or_default();
    let rows: Vec<_> = st
        .departments
        .iter()
        .map(|d| {
            let id = Some(d.id.clone());
            view! {
                <tr data-testid=format!("prod-dept-{}", d.id)>
                    <td>{dept_label(st, &id)}</td>
                    <td>{d.lead.clone()}</td>
                    <td>{d.status.clone()}</td>
                    <td>{live_of(st, &id)}</td>
                    <td class:warn={open_of(inbox, &d.id) > 0}>{open_of(inbox, &d.id)}</td>
                </tr>
            }
        })
        .collect();
    let none = st.departments.is_empty();
    view! {
        <div class="panel" data-testid="prod-master">
            <h3>{info.name.clone()}</h3>
            <p class="muted">{format!("{} \u{b7} {} \u{b7} {} \u{b7} {}", info.project_number, info.client, info.venue, info.status)}</p>
            <p data-testid="prod-totals">
                {format!("{} {} \u{b7} {} {}", tr("Fiches actives :"), st.summary.live_records, tr("Avis ouverts :"), inbox.open_total)}
            </p>
            {none.then(|| view! {
                <p class="muted" data-testid="prod-no-depts">{tr("Aucun d\u{e9}partement.")}
                    <button type="button" class="btn" data-testid="prod-seed" on:click=move |_| on_seed.run(())>
                        {tr("Ajouter les d\u{e9}partements standard")}</button></p>
            })}
            <table class="table">
                <thead><tr>
                    <th>{tr("D\u{e9}partement")}</th><th>{tr("Responsable")}</th><th>{tr("\u{c9}tat")}</th>
                    <th>{tr("Fiches")}</th><th>{tr("Avis ouverts")}</th>
                </tr></thead>
                <tbody>
                    <tr data-testid="prod-dept-master">
                        <td>{dept_label(st, &None)}</td><td></td><td></td><td>{live_of(st, &None)}</td><td>{"\u{2013}"}</td>
                    </tr>
                    {rows}
                </tbody>
            </table>
        </div>
    }
}

fn departments_tab(
    st: &ShowFileStateDto,
    inbox: &ChangeInboxDto,
    sel: RwSignal<Option<String>>,
) -> impl IntoView {
    let st = st.clone();
    let inbox = inbox.clone();
    let buttons: Vec<_> = st
        .departments
        .iter()
        .map(|d| {
            let id = d.id.clone();
            let id2 = d.id.clone();
            let label = dept_label(&st, &Some(d.id.clone()));
            view! {
                <button type="button" class="btn" data-testid=format!("prod-pick-{}", d.id)
                    aria-current=move || (sel.get().as_deref() == Some(id.as_str())).then_some("true")
                    on:click=move |_| sel.set(Some(id2.clone()))>{label}</button>
            }
        })
        .collect();
    let detail = move || {
        let Some(id) = sel.get() else {
            return view! { <p class="muted" data-testid="prod-pick-hint">{tr("Choisissez un d\u{e9}partement.")}</p> }.into_any();
        };
        let Some(d) = st.departments.iter().find(|d| d.id == id) else {
            return ().into_any();
        };
        let mine: Vec<_> = st
            .records
            .iter()
            .filter(|r| r.owner_dept.as_deref() == Some(&id))
            .collect();
        let modules: Vec<_> = d
            .modules
            .iter()
            .map(|m| {
                let n = mine.iter().filter(|r| &r.kind == m).count();
                view! { <li data-testid=format!("prod-module-{m}")>{format!("{m} ({n})")}</li> }
            })
            .collect();
        let rows: Vec<_> = mine
            .iter()
            .map(|r| {
                view! { <tr><td>{r.kind.clone()}</td><td>{r.id.clone()}</td><td>{r.revision}</td><td>{r.updated_at.clone()}</td></tr> }
            })
            .collect();
        let plans: Vec<_> = st
            .records
            .iter()
            .filter(|r| is_plan_record(&r.kind))
            .map(|r| {
                view! { <tr><td>{r.kind.clone()}</td><td>{r.id.clone()}</td><td>{dept_label(&st, &r.owner_dept)}</td><td>{r.revision}</td></tr> }
            })
            .collect();
        let open = open_of(&inbox, &id);
        view! {
            <div class="panel" data-testid="prod-dept-detail">
                <h3>{dept_label(&st, &Some(id.clone()))}</h3>
                <p class="muted">{format!("{} {}", tr("Avis ouverts :"), open)}</p>
                <ul data-testid="prod-modules">{modules}</ul>
                <table class="table">
                    <thead><tr><th>{tr("Type")}</th><th>"ID"</th><th>{tr("R\u{e9}v.")}</th><th>{tr("Modifi\u{e9}")}</th></tr></thead>
                    <tbody>{rows}</tbody>
                </table>
                <h4>{tr("Plans et calques")}</h4>
                <p class="muted">{tr("Liste des plans ma\u{ee}tres et des calques ; le dessin se fait dans Plans.")}</p>
                <table class="table" data-testid="prod-plans">
                    <thead><tr><th>{tr("Type")}</th><th>"ID"</th><th>{tr("Propri\u{e9}taire")}</th><th>{tr("R\u{e9}v.")}</th></tr></thead>
                    <tbody>{plans}</tbody>
                </table>
            </div>
        }
        .into_any()
    };
    view! {
        <div data-testid="prod-departments">
            <div class="btn-row">{buttons}</div>
            {detail}
        </div>
    }
}

fn changes_tab(
    st: &ShowFileStateDto,
    inbox: &ChangeInboxDto,
    note: RwSignal<String>,
    on_ack: Callback<(i64, String, String)>,
) -> impl IntoView {
    let empty = inbox.changes.is_empty();
    let items: Vec<_> = inbox
        .changes
        .iter()
        .map(|c| {
            let fields = if c.whole_record {
                tr("fiche enti\u{e8}re").to_string()
            } else {
                c.changed_fields.join(", ")
            };
            let notices: Vec<_> = c
                .notices
                .iter()
                .map(|n| {
                    let id = n.id;
                    let open = n.status == "open";
                    view! {
                        <tr data-testid=format!("prod-notice-{id}")>
                            <td>{dept_label(st, &Some(n.dept_id.clone()))}</td>
                            <td>{n.via.clone()}</td>
                            <td>{status_label(&n.status)}</td>
                            <td>{n.ack_by.clone().unwrap_or_default()}</td>
                            <td>{n.ack_note.clone()}</td>
                            <td>
                                {open.then(|| view! {
                                    <button type="button" class="btn" data-testid=format!("prod-ack-{id}")
                                        on:click=move |_| on_ack.run((id, "acknowledged".into(), note.get_untracked()))>
                                        {tr("Prendre en compte")}</button>
                                    <button type="button" class="btn" data-testid=format!("prod-noimpact-{id}")
                                        on:click=move |_| on_ack.run((id, "no_impact".into(), note.get_untracked()))>
                                        {tr("Aucun impact")}</button>
                                })}
                            </td>
                        </tr>
                    }
                })
                .collect();
            view! {
                <div class="panel" data-testid=format!("prod-change-{}", c.id)>
                    <h4>{format!("{} \u{b7} r\u{e9}v. {} \u{b7} {}", c.record_id, c.revision, fields)}</h4>
                    <p class="muted">{format!("{} \u{b7} {} \u{b7} {}", dept_label(st, &c.owner_dept), c.changed_by, c.created_at)}</p>
                    <table class="table">
                        <thead><tr>
                            <th>{tr("D\u{e9}partement")}</th><th>{tr("Pourquoi")}</th><th>{tr("\u{c9}tat")}</th>
                            <th>{tr("Par")}</th><th>"Note"</th><th></th>
                        </tr></thead>
                        <tbody>{notices}</tbody>
                    </table>
                </div>
            }
        })
        .collect();
    view! {
        <div data-testid="prod-changes">
            <p class="muted">
                {tr("Un changement signale un impact possible. Un d\u{e9}partement l\u{2019}a pris en compte seulement quand quelqu\u{2019}un l\u{2019}a confirm\u{e9} ici.")}
            </p>
            <input class="input" placeholder=tr("Note (facultative)") data-testid="prod-note"
                prop:value=move || note.get() on:input=move |e| note.set(event_target_value(&e)) />
            {empty.then(|| view! { <p class="muted" data-testid="prod-no-changes">{tr("Aucun changement \u{e0} traiter.")}</p> })}
            {items}
        </div>
    }
}

fn reports_tab(
    st: &ShowFileStateDto,
    on_report: Callback<(Option<String>, String)>,
) -> impl IntoView {
    let formats = [("csv", "CSV"), ("xlsx", "Excel"), ("pdf", "PDF")];
    let row = move |dept: Option<String>, label: String, key: String| {
        let btns: Vec<_> = formats
            .iter()
            .map(|(f, name)| {
                let d = dept.clone();
                let f2 = f.to_string();
                view! {
                    <button type="button" class="btn" data-testid=format!("prod-report-{key}-{f}")
                        on:click=move |_| on_report.run((d.clone(), f2.clone()))>{*name}</button>
                }
            })
            .collect();
        view! { <tr><td>{label}</td><td>{btns}</td></tr> }
    };
    let mut rows = vec![row(None, dept_label(st, &None), "master".into())];
    for d in &st.departments {
        rows.push(row(
            Some(d.id.clone()),
            dept_label(st, &Some(d.id.clone())),
            d.id.clone(),
        ));
    }
    view! {
        <div class="panel" data-testid="prod-reports">
            <p class="muted">{tr("Les rapports sont \u{e9}crits dans le dossier exports du projet ; un fichier existant n\u{2019}est jamais remplac\u{e9}.")}</p>
            <table class="table"><tbody>{rows}</tbody></table>
        </div>
    }
}

/// The section as the shell shows it. In the desktop build it talks to the
/// backend; in the browser demo there is no backend, so it says so.
#[component]
pub fn ProductionSection(open: Signal<bool>) -> impl IntoView {
    view! {
        {move || if !open.get() {
            view! {
                <div class="page" data-testid="section-production">
                    <div class="page-head"><h2>{tr("Production")}</h2></div>
                    <crate::components::NeedProject text=tr("Ouvrez un projet pour g\u{e9}rer sa production.") testid="prod-no-project" />
                </div>
            }.into_any()
        } else {
            connected().into_any()
        }}
    }
}

#[cfg(feature = "tauri")]
fn connected() -> impl IntoView {
    use crate::api::sf_call;
    let state: RwSignal<ShowFileStateDto> = RwSignal::new(Default::default());
    let inbox: RwSignal<ChangeInboxDto> = RwSignal::new(Default::default());
    let person = RwSignal::new(String::new());
    let error: RwSignal<Option<String>> = RwSignal::new(None);
    let message: RwSignal<Option<String>> = RwSignal::new(None);

    let refresh = move || {
        let p = person.get_untracked();
        leptos::task::spawn_local(async move {
            let s = sf_call::<ShowFileStateDto>("sf_state_for", serde_json::json!({ "person": p }))
                .await;
            match s {
                Ok(s) => {
                    let has = s.has_master;
                    state.set(s);
                    error.set(None);
                    if has {
                        match sf_call::<ChangeInboxDto>(
                            "sf_change_inbox",
                            serde_json::json!({ "person": p, "dept": null, "openOnly": true }),
                        )
                        .await
                        {
                            Ok(i) => inbox.set(i),
                            Err(e) => error.set(Some(e)),
                        }
                    }
                }
                Err(e) => error.set(Some(e)),
            }
        });
    };
    refresh();
    let run_state = move |cmd: &'static str, args: serde_json::Value| {
        leptos::task::spawn_local(async move {
            match sf_call::<ShowFileStateDto>(cmd, args).await {
                Ok(s) => {
                    state.set(s);
                    error.set(None);
                    refresh();
                }
                Err(e) => error.set(Some(e)),
            }
        });
    };
    view! {
        <ProductionView state=state.into() inbox=inbox.into() person=person error=error message=message
            on_refresh=Callback::new(move |_| refresh())
            on_create=Callback::new(move |info: ShowInfoDto| {
                run_state("sf_create_master", serde_json::json!({ "info": info, "actor": person.get_untracked() }))
            })
            on_seed=Callback::new(move |_| {
                let keys: Vec<String> = ["audio", "video", "lighting", "power", "staging_rigging"]
                    .map(String::from).into();
                run_state("sf_seed_templates", serde_json::json!({ "keys": keys, "actor": person.get_untracked() }))
            })
            on_ack=Callback::new(move |(id, outcome, note): (i64, String, String)| {
                let p = person.get_untracked();
                leptos::task::spawn_local(async move {
                    match sf_call::<ChangeInboxDto>(
                        "sf_acknowledge",
                        serde_json::json!({ "notificationId": id, "outcome": outcome, "person": p, "note": note }),
                    ).await {
                        Ok(_) => { error.set(None); refresh(); }
                        Err(e) => error.set(Some(e)),
                    }
                });
            })
            on_report=Callback::new(move |(dept, format): (Option<String>, String)| {
                let p = person.get_untracked();
                leptos::task::spawn_local(async move {
                    let at = crate::api::now_iso();
                    match sf_call::<ReportFileDto>(
                        "sf_export_report",
                        serde_json::json!({ "person": p, "dept": dept, "format": format, "generatedAt": at }),
                    ).await {
                        Ok(f) => { error.set(None); message.set(Some(f.path)); }
                        Err(e) => error.set(Some(e)),
                    }
                });
            })
        />
    }
}

#[cfg(not(feature = "tauri"))]
fn connected() -> impl IntoView {
    view! {
        <div class="page" data-testid="section-production">
            <div class="page-head"><h2>{tr("Production")}</h2></div>
            <p class="muted" data-testid="prod-desktop-only">
                {tr("La production est disponible dans l\u{2019}application de bureau.")}
            </p>
        </div>
    }
}
