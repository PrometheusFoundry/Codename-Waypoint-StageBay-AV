//! The non-drawing sections of the shell: dashboard, projects, takeoff,
//! reports and settings. Real data only (the engine's results and totals);
//! everything without a backend is a labelled concept, never sample numbers.

use crate::components::*;
use crate::format::{UnitMode, UnitView, format_length};
use crate::i18n::{fr, tr};
use crate::takeoff::{BulkBar, GroupBy, RowEdit, TakeoffGrouping, TakeoffTable};
use crate::workspace_state::TakeoffFilter;
use cablepath_app_dto::TakeoffSummaryDto;
use leptos::prelude::*;

/// Project page: the active project, its drawing and the core's counts. The
/// desktop commands (new, open, drawing) sit in the strip above; the browser
/// demo has no project store.
#[component]
pub fn ProjectsSection(
    project: String,
    project_path: Option<String>,
    drawing: Option<String>,
    summary: Option<TakeoffSummaryDto>,
    units: Signal<UnitMode>,
    /// True when the desktop project commands are mounted in the strip above.
    has_toolbar: bool,
    /// The open project's handles: the intake of its files (ADR-0016).
    #[prop(optional_no_strip)]
    intake: Option<ProjectCtl>,
) -> impl IntoView {
    let has_summary = summary.is_some();
    view! {
        <div class="page" data-testid="section-projects">
            {intake.map(|ctl| view! { <crate::intake_ui::IntakeSection ctl=ctl /> })}
            <KpiRibbon summary=summary units=units />
            // With the start panel, the name, folder and drawing are there.
            {(!has_toolbar).then(|| view! { <section class="card" aria-label=tr("Projet actif")>
                <dl class="facts">
                    <dt>{tr("Nom")}</dt><dd data-testid="dash-project">{crate::format::project_folder_name(&project).to_string()}</dd>
                    <dt>{tr("Dossier")}</dt>
                    <dd data-testid="dash-path">{project_path.unwrap_or_else(|| tr("\u{2014} (en m\u{e9}moire)").into())}</dd>
                    <dt>{tr("Dessin ouvert")}</dt>
                    <dd data-testid="dash-drawing">{drawing.unwrap_or_else(|| tr("Aucun dessin ouvert").into())}</dd>
                </dl>
            </section> })}
            {(!has_toolbar).then(|| view! { <p class="muted" data-testid="projects-demo-note">{tr("Cette version navigateur (d\u{e9}mo) n'a pas de magasin de projets : on ne peut ni cr\u{e9}er, ni ouvrir, ni enregistrer un projet. L'application de bureau (Tauri) ajoute ces commandes.")}</p> })}
            {(!has_summary).then(|| view! { <p class="muted">{tr("Aucun total du moteur : aucun projet charg\u{e9}.")}</p> })}
        </div>
    }
}

/// Takeoff manager (spec §10): the cable list derived by the core from the
/// routes and the pull sheet, never a copy. Search, filter and sort; tick
/// cables to assign a cable type to all of them or export just them. A
/// click on a cable opens it on the plan.
#[component]
pub fn TakeoffSection(
    entries: Vec<RouteEntry>,
    units: Signal<UnitMode>,
    selected: Signal<Option<String>>,
    on_select: Callback<String>,
    /// Saved project: the pull sheet reconciliation panel and bulk actions.
    #[prop(default = None)]
    project: Option<ProjectCtl>,
    /// Search text and filter, shared with the dock under the plan.
    #[prop(optional)]
    search: Option<RwSignal<String>>,
    #[prop(optional)] filter: Option<RwSignal<TakeoffFilter>>,
    /// Ticked cables (kept across screen rebuilds).
    #[prop(optional)]
    selection: Option<RwSignal<Vec<String>>>,
    /// Cable type names for the bulk select and the inline type.
    #[prop(optional)]
    types: Vec<String>,
    /// Grouping choice and collapsed groups (kept across screen rebuilds).
    #[prop(optional)]
    group_by: Option<RwSignal<GroupBy>>,
    #[prop(optional)] collapsed: Option<RwSignal<Vec<String>>>,
) -> impl IntoView {
    let n = entries.len();
    let ids: Vec<String> = entries.iter().map(|e| e.route_id.clone()).collect();
    let search = search.unwrap_or_else(|| RwSignal::new(String::new()));
    let filter = filter.unwrap_or_else(|| RwSignal::new(TakeoffFilter::default()));
    let open_ctl = project
        .filter(|c| c.open.get_untracked())
        .map(|c| c.takeoff);
    let edit = open_ctl.map(|ctl| RowEdit {
        ctl,
        types: StoredValue::new(types.clone()),
    });
    let bulk = match (open_ctl, selection) {
        (Some(ctl), Some(sel)) => Some(view! {
            <BulkBar entries=entries.clone() selection=sel ctl=ctl types=types />
        }),
        _ => None,
    };
    let selection = bulk.as_ref().and(selection);
    // Groups come from the core: only with an open project.
    let grouping = open_ctl.map(|ctl| TakeoffGrouping {
        by: group_by.unwrap_or_else(|| RwSignal::new(GroupBy::None)),
        collapsed: collapsed.unwrap_or_else(|| RwSignal::new(Vec::new())),
        groups: ctl.groups.into(),
    });
    let group_select = grouping.map(|g| {
        let options = GroupBy::ALL
            .into_iter()
            .map(|b| view! { <option value=b.attr() selected=move || g.by.get() == b>{b.label()}</option> })
            .collect_view();
        view! {
            <label class="bulk-field">
                <span>{tr("Grouper par")}</span>
                <select data-testid="tk-group-by" aria-label=tr("Grouper le takeoff par")
                    prop:value=move || g.by.get().attr()
                    on:change=move |ev| g.by.set(GroupBy::from_attr(&event_target_value(&ev)))>
                    {options}
                </select>
            </label>
        }
    });
    let filter_button = move |f: TakeoffFilter, text: &'static str| {
        view! {
            <button type="button" aria-pressed=move || (filter.get() == f).to_string()
                on:click=move |_| filter.set(f)>{tr(text)}</button>
        }
    };
    view! {
        <div class="page" data-testid="section-takeoff">
            <div class="tk-tools">
                <label class="search">
                    {crate::icons::search()}
                    <input type="search" class="mono" aria-label=tr("Rechercher un c\u{e2}ble") data-testid="tk-search"
                        placeholder=tr("ID, De, \u{c0}, type ou libell\u{e9}")
                        prop:value=move || search.get()
                        on:input=move |ev| search.set(event_target_value(&ev)) />
                </label>
                <div class="seg-control" role="group" aria-label=tr("Filtre") data-testid="tk-filter">
                    {filter_button(TakeoffFilter::All, fr!("Tous"))}
                    {filter_button(TakeoffFilter::Resolved, fr!("R\u{e9}solus"))}
                    {filter_button(TakeoffFilter::Unresolved, fr!("Non r\u{e9}solus"))}
                </div>
                {group_select}
                <span class="spacer"></span>
                <span class="muted" title=tr("Cliquez un c\u{e2}ble pour l'ouvrir sur le plan.")>{format!("{n} {}", tr("c\u{e2}ble(s)"))}</span>
            </div>
            {project.map(|ctl| view! { <ReconciliationPanel findings=ctl.reconciliation ids=ids on_select=on_select /> })}
            <div class="table-page" data-testid="takeoff-full">
                {match (selection, grouping, edit) {
                    (Some(sel), Some(gr), Some(ed)) => view! { <TakeoffTable entries=entries units=units on_select=on_select selected=selected
                        filter=Signal::from(filter) query=Signal::from(search) selection=sel grouping=gr edit=ed
                        issues=ed.ctl.issues /> }.into_any(),
                    (Some(sel), _, _) => view! { <TakeoffTable entries=entries units=units on_select=on_select selected=selected
                        filter=Signal::from(filter) query=Signal::from(search) selection=sel /> }.into_any(),
                    _ => view! { <TakeoffTable entries=entries units=units on_select=on_select selected=selected
                        filter=Signal::from(filter) query=Signal::from(search) /> }.into_any(),
                }}
            </div>
            {bulk}
        </div>
    }
}

/// Label of a reconciliation finding code.
pub fn recon_label(code: &str) -> &'static str {
    match code {
        "SHEET_ITEM_NO_ROUTE" => fr!("Lignes de la feuille sans parcours"),
        "ROUTE_NO_SHEET_REF" => fr!("Parcours sans ligne de feuille"),
        "CABLE_TYPE_MISMATCH" => fr!("Types de c\u{e2}ble diff\u{e9}rents"),
        "QUANTITY_MISMATCH" => fr!("Quantit\u{e9}s diff\u{e9}rentes"),
        "QUANTITY_UNREADABLE" => fr!("Quantit\u{e9}s illisibles"),
        "MISSING_ENDPOINT" => fr!("Origine ou destination manquante"),
        "DUPLICATE_RECORD" => fr!("Doublons possibles"),
        "UNRESOLVED_ASSIGNMENT" => fr!("Types de c\u{e2}ble non r\u{e9}solus"),
        _ => fr!("Autres"),
    }
}

const RECON_ORDER: [&str; 8] = [
    "SHEET_ITEM_NO_ROUTE",
    "ROUTE_NO_SHEET_REF",
    "UNRESOLVED_ASSIGNMENT",
    "CABLE_TYPE_MISMATCH",
    "QUANTITY_MISMATCH",
    "QUANTITY_UNREADABLE",
    "MISSING_ENDPOINT",
    "DUPLICATE_RECORD",
];

/// "Rapprochement" panel: the pull sheet against the routes, grouped by
/// kind. Read-only: clicking an id selects that cable.
#[component]
pub fn ReconciliationPanel(
    findings: RwSignal<Vec<cablepath_app_dto::ReconFindingDto>>,
    /// Cable ids present in the takeoff (only those can be selected).
    ids: Vec<String>,
    on_select: Callback<String>,
) -> impl IntoView {
    let ids = StoredValue::new(ids);
    let body = move || {
        let all = findings.get();
        if all.is_empty() {
            return view! { <p class="chip ok" data-testid="recon-clean">{tr("Feuille et parcours concordent : rien \u{e0} signaler")}</p> }.into_any();
        }
        RECON_ORDER
            .iter()
            .map(|code| {
                let group: Vec<_> = all.iter().filter(|f| f.code == *code).cloned().collect();
                (!group.is_empty()).then(|| {
                    let n = group.len();
                    let items = group
                        .into_iter()
                        .map(|f| {
                            let target = f.cable_id.clone().or_else(|| f.route_ids.first().cloned());
                            let link = target.filter(|t| ids.with_value(|i| i.contains(t))).map(|t| {
                                let shown = t.clone();
                                view! { <button type="button" class="btn compact mono" data-testid="recon-go"
                                    on:click=move |_| on_select.run(t.clone())>{shown}</button> }
                            });
                            view! { <li data-testid="recon-item" data-code=f.code.clone()>{link}<span>{crate::i18n_msg::tr_msg(&f.message)}</span></li> }
                        })
                        .collect_view();
                    view! {
                        <details class="recon-group" data-testid="recon-group" data-code=*code>
                            <summary>{format!("{} ({n})", tr(recon_label(code)))}</summary>
                            <ul class="recon-list">{items}</ul>
                        </details>
                    }
                })
            })
            .collect_view()
            .into_any()
    };
    let count = move || findings.with(Vec::len);
    view! {
        <details class="recon" data-testid="recon" class:clean=move || count() == 0>
            <summary title=tr("Compare la feuille appliqu\u{e9}e aux parcours. Rien n'est modifi\u{e9} automatiquement.")>
                {tr("Rapprochement feuille de tirage")}
                <span class=move || if count() == 0 { "chip ok" } else { "chip warn" } data-testid="recon-count">{count}</span>
            </summary>
            <div class="recon-body">{body}</div>
        </details>
    }
}

/// Delivery: the export settings on the left, what they will hold on the
/// right (the pull list and the real takeoff rows).
#[component]
pub fn ReportsSection(
    entries: Vec<RouteEntry>,
    units: Signal<UnitMode>,
    /// Saved-project handles: the real export card replaces the concept blocks.
    #[prop(default = None)]
    project: Option<ProjectCtl>,
) -> impl IntoView {
    let rows = entries
        .into_iter()
        .map(|e| {
            let ok = shows_resolved(&e.result);
            let required = e.result.required_length_um;
            view! {
                <tr>
                    <td class="mono">{e.route_id.clone()}</td>
                    <td>{e.label.clone()}</td>
                    <td class="mono num" class:unresolved=!ok>{move || match (ok, required) { (true, Some(v)) => format_length(v, units.get()), _ => unresolved().to_string() }}</td>
                    <td>{if ok { view! { <span class="chip ok">{tr("R\u{e9}solu")}</span> }.into_any() } else { unresolved_badge().into_any() }}</td>
                </tr>
            }
        })
        .collect_view();
    view! {
        <div class="page deliver" data-testid="section-reports">
            <div class="deliver-set">
                {match project {
                    Some(ctl) => view! { <ExportCard ctl=ctl /> }.into_any(),
                    None => view! { <NeedProject text=tr("Ouvrez un projet et importez un dessin pour exporter le takeoff.") testid="reports-no-project" /> }.into_any(),
                }}
            </div>
            <div class="deliver-view">
            {project.map(|ctl| view! { <crate::pull_ui::PullListCard ctl=ctl units=units /> })}
            <section class="card" aria-label=tr("Aper\u{e7}u")>
                <h3>{tr("C\u{e2}bles du takeoff")}</h3>
                <div class="table-page">
                    <table class="table" data-testid="report-preview">
                        <thead><tr><th>{tr("C\u{e2}ble")}</th><th>{tr("Libell\u{e9}")}</th><th class="num">{tr("Requis")}</th><th>{tr("Statut")}</th></tr></thead>
                        <tbody>{rows}</tbody>
                    </table>
                </div>
            </section>
            </div>
        </div>
    }
}

/// Settings: the unit control, then one row per setting.
#[component]
pub fn SettingsSection(
    units: RwSignal<UnitMode>,
    /// Stock inventory handles (absent: the card is not shown).
    #[prop(default = None)]
    stock: Option<InventoryCtl>,
    /// Saved-project handles (absent: no slack card, inventory stays in memory).
    #[prop(default = None)]
    project: Option<ProjectCtl>,
    /// Workspace whose keymap the shortcuts card edits (absent: no card).
    #[prop(default = None)]
    keys: Option<crate::workspace_state::Workspace>,
) -> impl IntoView {
    // Slack rules are per cable type: the library's active types first,
    // then the inventory families no type shadows.
    let families = Signal::derive(move || {
        let mut names: Vec<String> = stock
            .map(|c| {
                c.library.with(|l| {
                    l.iter()
                        .filter(|t| !t.archived)
                        .map(|t| t.name.clone())
                        .collect()
                })
            })
            .unwrap_or_default();
        let inventory = stock
            .and_then(|c| c.status.get())
            .map(|s| s.families.into_iter().map(|f| f.name).collect::<Vec<_>>())
            .unwrap_or_default();
        for f in inventory {
            if !names.iter().any(|n| n.eq_ignore_ascii_case(&f)) {
                names.push(f);
            }
        }
        names
    });
    // One group at a time, chosen on the left; a group with nothing in it is
    // not offered. The choice outlives the page, which is rebuilt on each save.
    let tab = keys.map_or_else(|| RwSignal::new(0), |ws| ws.settings_tab);
    let here = [
        true,
        project.is_some(),
        stock.is_some() || project.is_some(),
        project.is_some(),
        keys.is_some(),
    ];
    let shown = move || {
        let t = tab.get();
        if here.get(t).copied().unwrap_or(false) {
            t
        } else {
            0
        }
    };
    let hide = move |i: usize| move || shown() != i;
    let nav = [
        tr("Affichage"),
        tr("Mesures et mou"),
        tr("Fichiers"),
        tr("Sauvegardes"),
        tr("Raccourcis clavier"),
    ]
    .into_iter()
    .enumerate()
    .filter(|(i, _)| here[*i])
    .map(|(i, name)| {
        view! {
            <button type="button" class="nav-row" data-testid=format!("set-tab-{i}")
                aria-current=move || (shown() == i).then_some("true")
                on:click=move |_| tab.set(i)>{name}</button>
        }
    })
    .collect_view();
    view! {
        <div class="page sheet" data-testid="section-settings">
            <nav class="set-nav" aria-label=tr("R\u{e9}glages")>{nav}</nav>
            <div class="set-page">
            <div class="set-group" class:hidden=hide(0)>
            <section class="card" aria-label=tr("Unit\u{e9}s")>
                <h3>{tr("Unit\u{e9}s d'affichage")}</h3>
                <p class="muted small">{tr("Affichage seulement : chaque mode montre le m\u{ea}me entier exact du moteur (\u{b5}m). Le pieds-pouces est arrondi au 1/16 de pouce sup\u{e9}rieur.")}</p>
                <UnitControl units=units />
            </section>
            <crate::language_ui::LanguageCard />
            <crate::typography::TypographyCard />
            </div>
            <div class="set-group" class:hidden=hide(1)>
            {project.map(|ctl| view! { <crate::project_ui::MeasurementCard ctl=ctl /> })}
            {project.map(|ctl| view! { <SlackCard ctl=ctl families=families units=Signal::from(units) /> })}
            </div>
            <div class="set-group" class:hidden=hide(2)>
            {stock.map(|ctl| view! { <InventoryCard ctl=ctl units=Signal::from(units) saved=project.is_some() /> })}
            {project.map(|ctl| view! { <PullSheetCard ctl=ctl /> })}
            </div>
            <div class="set-group" class:hidden=hide(3)>
            {project.map(|ctl| view! { <crate::backups_ui::BackupsSection open=ctl.open /> })}
            </div>
            <div class="set-group" class:hidden=hide(4)>
            {keys.map(|ws| view! { <crate::shortcuts_ui::ShortcutsCard ws=ws /> })}
            </div>
            </div>
        </div>
    }
}

/// The unit mode control (metric and imperial), bound to one signal.
#[component]
pub fn UnitControl(units: RwSignal<UnitMode>) -> impl IntoView {
    let button = move |v: UnitView| {
        view! {
            <button type="button" aria-pressed=move || if units.get().view == v { "true" } else { "false" }
                on:click=move |_| units.update(|u| u.view = v)>
                {move || units.get().with_view(v).label()}
            </button>
        }
    };
    view! {
        <div class="seg-control" role="group" aria-label=tr("Unit\u{e9}s")>
            <span class="eyebrow">{tr("Unit\u{e9}")}</span>
            {UnitMode::VIEWS.map(button).collect_view()}
        </div>
    }
}
