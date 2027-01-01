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
    /// Project-wide timeline, and the history of a record (compare, restore).
    Activity,
    /// One-click production package.
    Package,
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

/// Words for a kind of record; a kind without a word is shown as it is.
pub fn kind_name(kind: &str) -> String {
    match kind {
        "equipment" => tr("\u{c9}quipement"),
        "patch" => tr("Patch"),
        "io_list" => tr("Liste d'entr\u{e9}es et sorties"),
        "mic_assignment" => tr("Attribution des micros"),
        "rf_coordination" => tr("Coordination RF"),
        "signal_flow" => tr("Flux de signal"),
        "task" => tr("T\u{e2}ches"),
        "led_wall" => tr("Murs LED"),
        "projector" => tr("Projecteurs vid\u{e9}o"),
        "camera" => tr("Cam\u{e9}ras"),
        "video_routing" => tr("Routage vid\u{e9}o"),
        "playback" => tr("Lecture"),
        "fixture" => tr("Appareils d'\u{e9}clairage"),
        "lighting_plot" => tr("Plan d'\u{e9}clairage"),
        "dmx_universe" => tr("Univers DMX"),
        "power_requirement" => tr("Besoins en alimentation"),
        "stage_config" => tr("Configuration de sc\u{e8}ne"),
        "rigging" => tr("Gr\u{e9}age"),
        "truss" => tr("Structures"),
        "weight_load" => tr("Charges"),
        "ground_support" => tr("Supports au sol"),
        "electrical_requirement" => tr("Besoins \u{e9}lectriques"),
        "power_distribution" => tr("Distribution"),
        "circuit" => tr("Circuits"),
        "consumption" => tr("Consommation"),
        "drawing_plan" => tr("Plan ma\u{ee}tre"),
        "layer" => tr("Calque"),
        "layer_item" => tr("\u{c9}l\u{e9}ment de calque"),
        _ => return kind.to_string(),
    }
    .to_string()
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
                <section class="start-form" data-testid="prod-create">
                    <h3>{tr("Fichier de production ma\u{ee}tre")}</h3>
                    <p class="muted">{tr("Ce projet n\u{2019}a pas encore de fichier de production ma\u{ee}tre.")}</p>
                    <div class="side-form">
                        <label class="wide">{tr("Nom du spectacle")}<input class="field" data-testid="prod-name"
                            prop:value=move || n_name.get() on:input=move |e| n_name.set(event_target_value(&e)) /></label>
                        <label>{tr("Num\u{e9}ro de projet")}<input class="field"
                            prop:value=move || n_num.get() on:input=move |e| n_num.set(event_target_value(&e)) /></label>
                        <label>{tr("Client")}<input class="field"
                            prop:value=move || n_client.get() on:input=move |e| n_client.set(event_target_value(&e)) /></label>
                        <label class="wide">{tr("Lieu")}<input class="field"
                            prop:value=move || n_venue.get() on:input=move |e| n_venue.set(event_target_value(&e)) /></label>
                        <button type="button" class="btn primary" data-testid="prod-create-btn"
                            on:click=move |_| on_create.run(ShowInfoDto {
                                name: n_name.get_untracked(),
                                project_number: n_num.get_untracked(),
                                client: n_client.get_untracked(),
                                venue: n_venue.get_untracked(),
                                status: "planning".into(),
                                revision: 0,
                            })>{tr("Cr\u{e9}er le fichier ma\u{ee}tre")}</button>
                    </div>
                </section>
            }
            .into_any();
        }
        match tab.get() {
            Tab::Master => master_tab(&st, &inbox.get(), on_seed).into_any(),
            Tab::Departments => departments_tab(&st, &inbox.get(), sel).into_any(),
            Tab::Changes => changes_tab(&st, &inbox.get(), note, on_ack).into_any(),
            Tab::Reports => reports_tab(&st, on_report).into_any(),
            Tab::Activity => activity_tab(&st, person).into_any(),
            Tab::Package => package_tab().into_any(),
        }
    };

    view! {
        <div class="page flush" data-testid="section-production">
            <div class="split-bar">
                {move || state.with(|s| s.has_master).then(|| view! {
                    <div class="cw-tabs">
                        {tab_btn(Tab::Master, tr("Tableau de bord"), "prod-tab-master")}
                        {tab_btn(Tab::Departments, tr("D\u{e9}partements"), "prod-tab-departments")}
                        {tab_btn(Tab::Changes, tr("Changements"), "prod-tab-changes")}
                        {tab_btn(Tab::Reports, tr("Rapports"), "prod-tab-reports")}
                        {tab_btn(Tab::Activity, tr("Activit\u{e9}"), "prod-tab-activity")}
                        {tab_btn(Tab::Package, tr("Paquet"), "prod-tab-package")}
                    </div>
                })}
                <span class="spacer"></span>
                <input class="field" placeholder=tr("Votre nom") aria-label=tr("Votre nom") data-testid="prod-person"
                    prop:value=move || person.get() on:input=move |e| person.set(event_target_value(&e)) />
                <button type="button" class="btn" data-testid="prod-refresh"
                    on:click=move |_| on_refresh.run(())>{tr("Actualiser")}</button>
            </div>
            {move || error.get().map(|e| view! { <p role="alert" class="blockers app-error" data-testid="prod-error">{e}</p> })}
            {move || message.get().map(|m| view! { <p class="chip ok" role="status" data-testid="prod-message">{m}</p> })}
            {body}
            <p class="page-foot" data-testid="prod-honesty">
                {tr("Les droits sont appliqu\u{e9}s par l\u{2019}application seulement : ce n\u{2019}est pas de la s\u{e9}curit\u{e9} cryptographique.")}
            </p>
        </div>
    }
}

/// A dash for a field left empty.
fn or_dash(s: &str) -> String {
    if s.trim().is_empty() {
        "\u{2013}".into()
    } else {
        s.to_string()
    }
}

/// Words for the status of the show or of a department; an unknown code is shown as it is.
fn show_status(s: &str) -> String {
    match s {
        "planning" => tr("Planification").into(),
        "prep" => tr("Pr\u{e9}paration").into(),
        "on_site" => tr("Sur place").into(),
        "wrapped" => tr("Termin\u{e9}").into(),
        "active" => tr("Actif").into(),
        "archived" => tr("Archiv\u{e9}").into(),
        _ => s.to_string(),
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
                    <td>{show_status(&d.status)}</td>
                    <td>{live_of(st, &id)}</td>
                    <td class:warn={open_of(inbox, &d.id) > 0}>{open_of(inbox, &d.id)}</td>
                </tr>
            }
        })
        .collect();
    let none = st.departments.is_empty();
    view! {
        <div class="split" data-testid="prod-master">
            <section class="split-main" aria-label=tr("D\u{e9}partements")>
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
            {none.then(|| view! {
                <p class="muted" data-testid="prod-no-depts">{tr("Aucun d\u{e9}partement.")}" "
                    <button type="button" class="btn" data-testid="prod-seed" on:click=move |_| on_seed.run(())>
                        {tr("Ajouter les d\u{e9}partements standard")}</button></p>
            })}
            </section>
            <aside class="split-side"><section>
                <h3>{info.name.clone()}</h3>
                <dl class="facts" data-testid="prod-totals">
                    <dt>{tr("Num\u{e9}ro de projet")}</dt><dd>{or_dash(&info.project_number)}</dd>
                    <dt>{tr("Client")}</dt><dd>{or_dash(&info.client)}</dd>
                    <dt>{tr("Lieu")}</dt><dd>{or_dash(&info.venue)}</dd>
                    <dt>{tr("\u{c9}tat")}</dt><dd>{show_status(&info.status)}</dd>
                    <dt>{tr("Fiches actives")}</dt><dd>{st.summary.live_records}</dd>
                    <dt>{tr("Avis ouverts")}</dt><dd>{inbox.open_total}</dd>
                </dl>
            </section></aside>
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
                <button type="button" class="nav-row" data-testid=format!("prod-pick-{}", d.id)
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
                view! { <li data-testid=format!("prod-module-{m}")>{kind_name(m)}" "<span class="mono">{n}</span></li> }
            })
            .collect();
        let rows: Vec<_> = mine
            .iter()
            .map(|r| {
                view! { <tr><td>{kind_name(&r.kind)}</td><td>{r.id.clone()}</td><td>{r.revision}</td><td>{r.updated_at.clone()}</td></tr> }
            })
            .collect();
        let plans: Vec<_> = st
            .records
            .iter()
            .filter(|r| is_plan_record(&r.kind))
            .map(|r| {
                view! { <tr><td>{kind_name(&r.kind)}</td><td>{r.id.clone()}</td><td>{dept_label(&st, &r.owner_dept)}</td><td>{r.revision}</td></tr> }
            })
            .collect();
        let open = open_of(&inbox, &id);
        view! {
            <div data-testid="prod-dept-detail">
                <h3>{dept_label(&st, &Some(id.clone()))}</h3>
                <p class="muted">{format!("{} {}", tr("Avis ouverts :"), open)}</p>
                <ul class="modules" data-testid="prod-modules">{modules}</ul>
                {if rows.is_empty() {
                    view! { <p class="muted" data-testid="prod-no-records">{tr("Aucune fiche pour ce d\u{e9}partement.")}</p> }.into_any()
                } else {
                    view! {
                <table class="table">
                    <thead><tr><th>{tr("Type")}</th><th>"ID"</th><th>{tr("R\u{e9}v.")}</th><th>{tr("Modifi\u{e9}")}</th></tr></thead>
                    <tbody>{rows}</tbody>
                </table>
                    }.into_any()
                }}
                <h3>{tr("Plans et calques")}</h3>
                <p class="muted">{tr("Liste des plans ma\u{ee}tres et des calques ; le dessin se fait dans Plans.")}</p>
                {(!plans.is_empty()).then(|| view! {
                <table class="table" data-testid="prod-plans">
                    <thead><tr><th>{tr("Type")}</th><th>"ID"</th><th>{tr("Propri\u{e9}taire")}</th><th>{tr("R\u{e9}v.")}</th></tr></thead>
                    <tbody>{plans}</tbody>
                </table>
                })}
            </div>
        }
        .into_any()
    };
    view! {
        <div class="split nav-left" data-testid="prod-departments">
            <nav class="split-side" aria-label=tr("D\u{e9}partements")>{buttons}</nav>
            <section class="split-main">{detail}</section>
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
                <section data-testid=format!("prod-change-{}", c.id)>
                    <h3>{format!("{} \u{b7} {} {} \u{b7} {}", c.record_id, tr("r\u{e9}v."), c.revision, fields)}</h3>
                    <p class="muted">{format!("{} \u{b7} {} \u{b7} {}", dept_label(st, &c.owner_dept), c.changed_by, c.created_at)}</p>
                    <table class="table">
                        <thead><tr>
                            <th>{tr("D\u{e9}partement")}</th><th>{tr("Pourquoi")}</th><th>{tr("\u{c9}tat")}</th>
                            <th>{tr("Par")}</th><th>"Note"</th><th></th>
                        </tr></thead>
                        <tbody>{notices}</tbody>
                    </table>
                </section>
            }
        })
        .collect();
    view! {
        <div class="split-main" data-testid="prod-changes">
            <div class="split-bar">
                <input class="field grow" placeholder=tr("Note (facultative)") aria-label=tr("Note (facultative)") data-testid="prod-note"
                    prop:value=move || note.get() on:input=move |e| note.set(event_target_value(&e)) />
            </div>
            <p class="muted">
                {tr("Un changement signale un impact possible. Un d\u{e9}partement l\u{2019}a pris en compte seulement quand quelqu\u{2019}un l\u{2019}a confirm\u{e9} ici.")}
            </p>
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
        view! { <tr><td>{label}</td><td><div class="btn-row">{btns}</div></td></tr> }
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
        <div class="split-main" data-testid="prod-reports">
            <table class="table reports-table">
                <thead><tr><th>{tr("Rapport")}</th><th>{tr("Format")}</th></tr></thead>
                <tbody>{rows}</tbody>
            </table>
            <p class="muted">{tr("Les rapports sont \u{e9}crits dans le dossier exports du projet ; un fichier existant n\u{2019}est jamais remplac\u{e9}.")}</p>
        </div>
    }
}

/// Timeline and record history: they read the backend, so the browser demo
/// only says so.
#[cfg(feature = "tauri")]
fn activity_tab(st: &ShowFileStateDto, person: RwSignal<String>) -> impl IntoView {
    let departments: Vec<(String, String)> = st
        .departments
        .iter()
        .map(|d| (d.id.clone(), dept_label(st, &Some(d.id.clone()))))
        .collect();
    view! { <crate::history_ui::connected::ActivityPanel person=person departments=departments /> }
}

#[cfg(not(feature = "tauri"))]
fn activity_tab(_st: &ShowFileStateDto, _person: RwSignal<String>) -> impl IntoView {
    view! { <p class="muted split-main" data-testid="prod-activity-desktop-only">{tr("L\u{2019}activit\u{e9} est disponible dans l\u{2019}application de bureau.")}</p> }
}

#[cfg(feature = "tauri")]
fn package_tab() -> impl IntoView {
    view! { <crate::history_ui::connected::PackagePanel /> }
}

#[cfg(not(feature = "tauri"))]
fn package_tab() -> impl IntoView {
    view! { <p class="muted split-main" data-testid="prod-package-desktop-only">{tr("Le paquet de production est disponible dans l\u{2019}application de bureau.")}</p> }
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
