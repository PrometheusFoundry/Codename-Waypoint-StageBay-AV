//! The non-drawing sections of the shell: dashboard, projects, takeoff,
//! reports and settings. Real data only (the engine's results and totals);
//! everything without a backend is a labelled concept, never sample numbers.

use crate::components::*;
use crate::format::{UnitMode, UnitView, format_length};
use crate::i18n::{fr, tr};
use crate::icons;
use crate::takeoff::{BulkBar, GroupBy, RowEdit, TakeoffGrouping, TakeoffTable};
use crate::workspace_state::TakeoffFilter;
use cablepath_app_dto::TakeoffSummaryDto;
use leptos::prelude::*;

/// A "Concept" tag for panels that show a design, not working behaviour.
fn concept_chip() -> impl IntoView {
    view! { <span class="chip concept" title=tr("Maquette : aucun comportement derri\u{e8}re")>{tr("Concept \u{b7} non construit")}</span> }
}

/// Dashboard: the active project, the open drawing and the core's counts.
#[component]
pub fn Dashboard(
    project: String,
    project_path: Option<String>,
    drawing: Option<String>,
    summary: Option<TakeoffSummaryDto>,
    units: Signal<UnitMode>,
) -> impl IntoView {
    let has_summary = summary.is_some();
    view! {
        <div class="page" data-testid="section-dashboard">
            <div class="page-head"><h2>{tr("Tableau de bord")}</h2></div>
            <div class="page-grid">
                <section class="card" aria-label=tr("Projet actif")>
                    <p class="eyebrow">{tr("Projet actif")}</p>
                    <dl class="facts">
                        <dt>{tr("Nom")}</dt><dd class="mono" data-testid="dash-project">{project}</dd>
                        <dt>{tr("Dossier")}</dt>
                        <dd class="mono" data-testid="dash-path">{project_path.unwrap_or_else(|| tr("\u{2014} (en m\u{e9}moire)").into())}</dd>
                        <dt>{tr("Dessin ouvert")}</dt>
                        <dd class="mono" data-testid="dash-drawing">{drawing.unwrap_or_else(|| tr("Aucun dessin ouvert").into())}</dd>
                    </dl>
                </section>
                <section class="card" aria-label=tr("Projets r\u{e9}cents")>
                    <NotBuilt title=tr("Projets r\u{e9}cents") note=tr("Aucune liste de projets n'est enregistr\u{e9}e pour l'instant : le magasin de projets n'existe pas encore. Rien n'est affich\u{e9} en attendant.") />
                </section>
            </div>
            <KpiRibbon summary=summary units=units />
            {(!has_summary).then(|| view! { <p class="muted">{tr("Aucun total du moteur : aucun projet charg\u{e9}.")}</p> })}
        </div>
    }
}

/// Projects: the Tauri toolbar lives in the command strip above; the browser
/// demo has no project store. Client and event fields and pull sheets are
/// concepts.
#[component]
pub fn ProjectsSection(
    /// True when the Tauri project/plan toolbar is mounted in the strip above.
    has_toolbar: bool,
) -> impl IntoView {
    view! {
        <div class="page" data-testid="section-projects">
            <div class="page-head"><h2>{tr("Projets")}</h2></div>
            {if has_toolbar {
                view! { <p class="muted" data-testid="projects-toolbar-note">{tr("Nouveau, Ouvrir et Enregistrer la d\u{e9}mo : barre de commandes au-dessus de cette page.")}</p> }.into_any()
            } else {
                view! { <NotBuilt title=tr("Magasin de projets") note=tr("Cette version navigateur (d\u{e9}mo) n'a pas de magasin de projets : on ne peut ni cr\u{e9}er, ni ouvrir, ni enregistrer un projet. L'application de bureau (Tauri) ajoute ces commandes.") /> }.into_any()
            }}
            <section class="concept-block" aria-label=tr("Fiche projet")>
                <h3>{tr("Fiche projet")} {concept_chip()}</h3>
                <div class="concept-rows">
                    <div class="concept-row"><span class="grow">{tr("Client")}</span><input class="field" disabled=true aria-label=tr("Client") /></div>
                    <div class="concept-row"><span class="grow">{tr("\u{c9}v\u{e9}nement")}</span><input class="field" disabled=true aria-label=tr("\u{c9}v\u{e9}nement") /></div>
                    <div class="concept-row"><span class="grow">{tr("Salle / site")}</span><input class="field" disabled=true aria-label=tr("Salle ou site") /></div>
                </div>
            </section>
            <section class="concept-block" aria-label=tr("Pull sheets") data-testid="pull-sheets">
                <h3>{tr("Pull sheets")} {concept_chip()}</h3>
                <p class="muted small">{tr("Importer une liste de pr\u{e9}paration, la rapprocher des c\u{e2}bles calcul\u{e9}s et traiter les conflits. Les listes historiques ne servent que de comparaison : elles ne modifient jamais une longueur.")}</p>
                <div class="concept-rows">
                    <div class="concept-row"><span class="grow">{tr("Importer")}</span><button type="button" class="btn" disabled=true title=tr("Pas encore construit")>{tr("Importer\u{2026}")}</button></div>
                    <div class="concept-row"><span class="grow">{tr("Rapprocher")}</span><button type="button" class="btn" disabled=true title=tr("Pas encore construit")>{tr("Rapprocher")}</button></div>
                    <div class="concept-row"><span class="grow">{tr("Conflits")}</span><span class="muted small">{tr("\u{2014}")}</span></div>
                </div>
            </section>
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
            <div class="page-head"><h2>{tr("Takeoff")}</h2><span class="muted">{format!("{n} {}", tr("c\u{e2}ble(s)"))}</span></div>
            {project.map(|ctl| view! { <ReconciliationPanel findings=ctl.reconciliation ids=ids on_select=on_select /> })}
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
                <span class="muted small">{tr("Cliquez un c\u{e2}ble pour l'ouvrir sur le plan.")}</span>
            </div>
            {bulk}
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
        <section class="card recon" data-testid="recon" aria-label=tr("Rapprochement feuille de tirage")>
            <h3>{icons::alert_triangle()}{tr("Rapprochement feuille de tirage")}
                <span class="chip mini" data-testid="recon-count">{count}</span></h3>
            <p class="muted small">{tr("Compare la feuille appliqu\u{e9}e aux parcours. Rien n'est modifi\u{e9} automatiquement.")}</p>
            {body}
        </section>
    }
}

const REPORT_COLUMNS: [&str; 6] = [
    fr!("C\u{e2}ble"),
    fr!("Libell\u{e9}"),
    fr!("Requis"),
    fr!("Touret"),
    fr!("Marge"),
    fr!("Statut"),
];

/// Reports: export column chooser and formats (all concept, disabled) with a
/// preview made of the real rows.
#[component]
pub fn ReportsSection(
    entries: Vec<RouteEntry>,
    units: Signal<UnitMode>,
    /// Saved-project handles: the real export card replaces the concept blocks.
    #[prop(default = None)]
    project: Option<ProjectCtl>,
) -> impl IntoView {
    let columns = REPORT_COLUMNS
        .iter()
        .map(|c| view! { <label><input type="checkbox" checked=true disabled=true />{tr(c)}</label> })
        .collect_view();
    let rows = entries
        .into_iter()
        .map(|e| {
            let ok = shows_resolved(&e.result);
            let required = e.result.required_length_um;
            view! {
                <tr>
                    <td class="mono">{e.route_id.clone()}</td>
                    <td>{e.label.clone()}</td>
                    <td class="mono num">{move || match (ok, required) { (true, Some(v)) => format_length(v, units.get()), _ => unresolved().to_string() }}</td>
                    <td>{if ok { view! { <span class="chip ok">{tr("R\u{e9}solu")}</span> }.into_any() } else { unresolved_badge().into_any() }}</td>
                </tr>
            }
        })
        .collect_view();
    view! {
        <div class="page" data-testid="section-reports">
            <div class="page-head"><h2>{tr("Rapports")}</h2>{project.is_none().then(concept_chip)}</div>
            {match project {
                Some(ctl) => view! {
                    <ExportCard ctl=ctl />
                    <crate::pull_ui::PullListCard ctl=ctl units=units />
                }.into_any(),
                None => view! {
                    <section class="concept-block" aria-label=tr("Colonnes export")>
                        <h3>{tr("Colonnes de l'export")}</h3>
                        <div class="check-list">{columns}</div>
                    </section>
                    <section class="concept-block" aria-label=tr("Formats")>
                        <h3>{tr("Formats")}</h3>
                        <div class="plan-bar">
                            <button type="button" class="btn" disabled=true title=tr("Pas encore construit (M5)")>{tr("CSV")}</button>
                            <button type="button" class="btn" disabled=true title=tr("Pas encore construit (M5)")>{tr("XLSX")}</button>
                            <button type="button" class="btn" disabled=true title=tr("Pas encore construit (M5)")>{tr("PDF")}</button>
                        </div>
                    </section>
                }.into_any(),
            }}
            <section class="card" aria-label=tr("Aper\u{e7}u")>
                <p class="eyebrow">{tr("Aper\u{e7}u \u{b7} lignes r\u{e9}elles du takeoff")}</p>
                <div class="table-page">
                    <table class="table" data-testid="report-preview">
                        <thead><tr><th>{tr("C\u{e2}ble")}</th><th>{tr("Libell\u{e9}")}</th><th class="num">{tr("Requis")}</th><th>{tr("Statut")}</th></tr></thead>
                        <tbody>{rows}</tbody>
                    </table>
                </div>
            </section>
        </div>
    }
}

/// Settings: the unit control is live; everything else is a labelled concept.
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
    let concept_row = |label: &'static str, hint: &'static str| {
        view! {
            <div class="concept-row">
                <span class="grow">{tr(label)}</span>
                <span class="muted small">{tr(hint)}</span>
            </div>
        }
    };
    view! {
        <div class="page" data-testid="section-settings">
            <div class="page-head"><h2>{tr("R\u{e9}glages")}</h2></div>
            <section class="card" aria-label=tr("Unit\u{e9}s")>
                <h3>{icons::sliders()}{tr("Unit\u{e9}s d'affichage")}</h3>
                <p class="muted small">{tr("Affichage seulement : chaque mode montre le m\u{ea}me entier exact du moteur (\u{b5}m). Le pieds-pouces est arrondi au 1/16 de pouce sup\u{e9}rieur.")}</p>
                <UnitControl units=units />
            </section>
            <crate::language_ui::LanguageCard />
            <crate::typography::TypographyCard />
            {stock.map(|ctl| view! { <InventoryCard ctl=ctl units=Signal::from(units) saved=project.is_some() /> })}
            {project.map(|ctl| view! { <crate::project_ui::MeasurementCard ctl=ctl /> })}
            {project.map(|ctl| view! { <PullSheetCard ctl=ctl /> })}
            {project.map(|ctl| view! { <SlackCard ctl=ctl families=families units=Signal::from(units) /> })}
            {project.map(|ctl| view! { <crate::signal_ui::SignalFlowCard ctl=ctl /> })}
            {project.map(|ctl| view! { <crate::show_ui::ShowCard ctl=ctl /> })}
            {project.map(|ctl| view! { <crate::backups_ui::BackupsSection open=ctl.open /> })}
            {keys.map(|ws| view! { <crate::shortcuts_ui::ShortcutsCard ws=ws /> })}
            <section class="concept-block" aria-label=tr("Param\u{e8}tres du moteur")>
                <h3>{tr("Param\u{e8}tres du moteur")} {concept_chip()}</h3>
                <div class="concept-rows">
                    {project.is_none().then(|| concept_row(fr!("Mou de tirage (% min / max)"), fr!("d\u{e9}cid\u{e9}, moteur \u{e0} venir")))}
                    {concept_row(fr!("Longueurs de touret (stock)"), if project.is_some() { fr!("inventaire ci-dessus, enregistr\u{e9} dans le projet") } else { fr!("inventaire ci-dessus, en m\u{e9}moire") })}
                    {concept_row(fr!("Catalogue de c\u{e2}bles enregistr\u{e9} dans le projet"), fr!("migration du magasin : \u{e0} venir"))}
                </div>
            </section>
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
