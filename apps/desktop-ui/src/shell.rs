//! Application shell: title bar, project toolbar and the screen layout.

use crate::components::*;
use crate::format::UnitMode;
use crate::i18n::{fr, tr};
use crate::icons;
use crate::sections::*;
use crate::workspace_state::{Section, Selection, Space, Tool, Workspace};
use cablepath_app_dto::TakeoffSummaryDto;
use leptos::prelude::*;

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

/// Start panel of the project page: the open project, New and Open through the
/// system's file window, the recent projects, and a typed path for the rest.
/// Renders nothing when no backend is available (demo builds). The core
/// validates every path.
#[component]
pub fn ProjectToolbar(
    available: bool,
    path: RwSignal<String>,
    active_path: Signal<Option<String>>,
    /// Projects opened before on this computer, last one first.
    #[prop(optional)]
    recent: Signal<Vec<String>>,
    /// The work goes to the unnamed project (nothing is lost, no folder chosen).
    #[prop(optional)]
    scratch: Signal<bool>,
    error: Signal<Option<String>>,
    busy: Signal<bool>,
    on_action: Callback<(ProjectAction, String)>,
    /// More buttons for the open project.
    #[prop(optional)]
    children: Option<Children>,
) -> impl IntoView {
    if !available {
        return ().into_any();
    }
    // An empty path makes the action ask with the file window.
    let ask =
        move |action: ProjectAction, class: &'static str, id: &'static str, text: &'static str| {
            view! {
                <button type="button" class=class data-testid=id disabled=move || busy.get()
                    on:click=move |_| on_action.run((action, String::new()))>{text}</button>
            }
        };
    let typed = move |action: ProjectAction, id: &'static str, text: &'static str| {
        view! {
            <button type="button" class="btn" data-testid=id
                disabled=move || busy.get() || path.with(|p| p.trim().is_empty())
                on:click=move |_| on_action.run((action, path.get_untracked()))>{text}</button>
        }
    };
    let short = |p: &str| {
        crate::format::project_folder_name(p)
            .trim_end_matches(".cablepath")
            .to_string()
    };
    let name = move || match active_path.get() {
        Some(p) => short(&p),
        None => tr("Sans projet").to_string(),
    };
    let others = move || {
        let open = active_path.get();
        let mut list = recent.get();
        list.retain(|p| Some(p) != open.as_ref());
        list
    };
    view! {
        <section aria-label=tr("Projet") class="project-toolbar project-file">
            <div class="start-name">
                <h2>{name}</h2>
                <p class="muted" data-testid="active-project">
                    {move || match active_path.get() {
                        Some(p) => p,
                        None if scratch.get() => tr("Aucun projet nomm\u{e9} ouvert : le travail est gard\u{e9} sur ce poste.").to_string(),
                        None => tr("Projet actif : \u{e9}chantillon synth\u{e9}tique int\u{e9}gr\u{e9} (non enregistr\u{e9})").to_string(),
                    }}
                </p>
            </div>
            {ask(ProjectAction::New, "btn primary", "project-new", tr("Nouveau projet"))}
            {ask(ProjectAction::Open, "btn", "project-open", tr("Ouvrir"))}
            {children.map(|c| c())}
            <details class="by-path">
                <summary>{tr("Saisir l'emplacement du fichier")}</summary>
                <input type="text" class="mono" data-testid="project-path" aria-label=tr("Projet (.cablepath)")
                    placeholder=tr("Chemin complet du dossier du projet (.cablepath ajout\u{e9} s'il manque)")
                    value=path.get_untracked() prop:value=move || path.get()
                    on:input=move |ev| path.set(event_target_value(&ev)) />
                {typed(ProjectAction::New, "project-path-new", tr("Cr\u{e9}er"))}
                {typed(ProjectAction::Open, "project-path-open", tr("Ouvrir"))}
                {typed(ProjectAction::SaveDemo, "project-path-demo", tr("Enregistrer la d\u{e9}mo synth\u{e9}tique"))}
            </details>
            {move || error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="project-error">{crate::i18n_msg::tr_msg(&e)}</p> })}
            {move || {
                let list = others();
                (!list.is_empty()).then(|| view! {
                    <div class="recent" data-testid="recent-projects">
                        <h3>{tr("Projets r\u{e9}cents")}</h3>
                        <ul>{list.into_iter().map(|p| {
                            let open = p.clone();
                            view! {
                                <li><button type="button" class="nav-row" data-testid="recent-project" title=p.clone()
                                    disabled=move || busy.get()
                                    on:click=move |_| on_action.run((ProjectAction::Open, open.clone()))>
                                    <span>{short(&p)}</span>
                                    <span class="muted">{p.clone()}</span>
                                </button></li>
                            }
                        }).collect_view()}</ul>
                    </div>
                })
            }}
        </section>
    }
    .into_any()
}

/// A `.dxf` or `.dwg` name in the `project` prop is a drawing, not a project folder
/// (the demo and desktop shells pass the open drawing's file name there).
fn is_drawing_name(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.ends_with(".dxf") || n.ends_with(".dwg")
}

/// Workspace bar label, translated when drawn.
fn tab_label(s: Section) -> &'static str {
    match s {
        Section::Projects => tr("Projet"),
        Section::Drawings => tr("Plans"),
        Section::Takeoff => tr("Takeoff c\u{e2}bles"),
        Section::Library => tr("Biblioth\u{e8}que"),
        Section::Equipment => tr("Types d'\u{e9}quipement"),
        Section::Stock => tr("Inventaire"),
        Section::Reports => tr("Rapports"),
        Section::Validation => tr("Validation"),
        Section::Cues => tr("Cues"),
        Section::Live => tr("En direct"),
        Section::LiveOps => tr("Op\u{e9}rations live"),
        Section::Lighting => tr("\u{c9}clairage"),
        Section::Settings => tr("R\u{e9}glages"),
        Section::SystemDesign => tr("Conception du syst\u{e8}me"),
        Section::Gear => tr("\u{c9}quipement et patch"),
        Section::Rigging => tr("Gr\u{e9}age et optique"),
        Section::Racks => tr("Baies"),
        Section::IpList => tr("Liste IP"),
        Section::Sources => tr("Sources r\u{e9}seau"),
        Section::DmxMonitor => tr("DMX sur le r\u{e9}seau"),
        Section::GearList => tr("Liste mat\u{e9}riel"),
        Section::VideoLed => tr("Vid\u{e9}o et LED"),
        Section::MediaServer => tr("Serveur m\u{e9}dia"),
        Section::Audio => tr("Audio"),
        Section::Production => tr("Production"),
        Section::Checks => tr("V\u{e9}rifications"),
    }
}

/// Bottom bar label of a workspace.
pub fn space_label(s: Space) -> &'static str {
    match s {
        Space::Project => tr("Projet"),
        Space::SystemDesign => tr("Conception"),
        Space::CablePath => tr("Cable Path"),
        Space::VideoLed => tr("Vid\u{e9}o et LED"),
        Space::MediaServer => tr("Serveur m\u{e9}dia"),
        Space::Audio => tr("Audio"),
        Space::ShowControl => tr("Conduite"),
        Space::Network => tr("R\u{e9}seau"),
        Space::Documentation => tr("Documentation"),
        Space::Deliver => tr("Livraison"),
    }
}

fn space_icon(s: Space) -> AnyView {
    match s {
        Space::Project => icons::folder().into_any(),
        Space::SystemDesign => icons::diagram().into_any(),
        Space::CablePath => icons::route().into_any(),
        Space::VideoLed => icons::led_wall().into_any(),
        Space::MediaServer => icons::play_stack().into_any(),
        Space::Audio => icons::sliders().into_any(),
        Space::ShowControl => icons::clock().into_any(),
        Space::Network => icons::network().into_any(),
        Space::Documentation => icons::report().into_any(),
        Space::Deliver => icons::download().into_any(),
    }
}

/// Pages where the project explorer helps: the plan, the cable list and the
/// checks. Elsewhere the page takes the whole width.
fn has_explorer(s: Section) -> bool {
    matches!(
        s,
        Section::Drawings | Section::Takeoff | Section::Validation
    )
}

/// A top bar button that shows or hides one docked panel.
fn panel_toggle(
    shown: Signal<bool>,
    testid: &'static str,
    title: Signal<String>,
    icon: AnyView,
    on_click: impl Fn() + 'static,
) -> impl IntoView {
    view! {
        <button type="button" class="bar-btn" data-testid=testid title=title aria-label=title
            aria-expanded=move || shown.get().to_string()
            on:click=move |_| on_click()>
            {icon}
        </button>
    }
}

/// The one bar at the top: menus left, the project and its save state in the
/// middle, checks, search and the three panel buttons right. The save text is
/// honest about routes kept in memory only.
#[allow(clippy::too_many_arguments)]
fn top_bar(
    ws: Workspace,
    project: String,
    drawing: Option<String>,
    synthetic: bool,
    section: RwSignal<Section>,
    saved: bool,
    issues: Option<Signal<Vec<cablepath_app_dto::ValidationIssueDto>>>,
) -> impl IntoView {
    let on_plan = move || section.get() == Section::Drawings;
    let explorer_shown = Signal::derive(move || !ws.sidebar_collapsed.get());
    let explorer_title = Signal::derive(move || {
        let what = if ws.sidebar_collapsed.get() {
            tr("Afficher l'explorateur")
        } else {
            tr("Masquer l'explorateur")
        };
        match ws
            .keymap
            .with(|km| km.labels(crate::keymap::Action::ToggleSidebar))
        {
            k if k.is_empty() => what.to_string(),
            k => format!("{what} ({k})"),
        }
    });
    let dock_title = Signal::derive(move || {
        if ws.drawer.get() {
            tr("Masquer les pistes").to_string()
        } else {
            tr("Afficher les pistes").to_string()
        }
    });
    let inspector_title = Signal::derive(move || {
        if ws.context_open.get() {
            tr("Masquer l'inspecteur").to_string()
        } else {
            tr("Afficher l'inspecteur").to_string()
        }
    });
    view! {
        <header class="topbar">
            <crate::menu_ui::MenuBar ws=ws section=section />
            <div class="tb-title">
                <button type="button" class="proj-select" data-testid="project-select" title=project.clone()
                    aria-label=tr("Ouvrir la section Projets")
                    on:click=move |_| section.set(Section::Projects)>
                    <span class="name" data-testid="project-name">{crate::format::project_folder_name(&project).to_string()}</span>
                </button>
                {drawing.map(|d| {
                    let title = d.clone();
                    view! { <span class="crumb" data-testid="drawing-name" title=title>{d}</span> }
                })}
                {if saved {
                    view! { <span class="save-state ok" data-testid="save-state" title=tr("Chaque modification est enregistr\u{e9}e dans le dossier du projet")>{tr("Enregistr\u{e9}")}</span> }.into_any()
                } else {
                    view! { <span class="save-state" data-testid="save-state" title=tr("Les c\u{e2}bles trac\u{e9}s restent en m\u{e9}moire : aucune sauvegarde n'est faite")>{tr("Non enregistr\u{e9}")}</span> }.into_any()
                }}
                {synthetic.then(|| view! {
                    <span class="synthetic" role="note" title=tr(SYNTHETIC_FULL) aria-label=tr(SYNTHETIC_FULL)>{tr("Donn\u{e9}es d'exemple")}</span>
                })}
            </div>
            <div class="tb-right">
                {issues.map(|v| {
                    let status = move || v.with(|l| crate::validation_ui::status_text(l));
                    view! {
                        <button type="button" class=move || format!("chip v-status {}", status().1) data-testid="validation-status"
                            title=move || { let (e, w, i) = v.with(|l| crate::validation_ui::counts(l)); format!("{} : {e} {}, {w} {}, {i} {}. {}", tr("Validation du projet"), tr("erreur(s)"), tr("avertissement(s)"), tr("info(s)"), tr("Ouvrir le panneau.")) }
                            on:click=move |_| section.set(Section::Validation)>
                            {move || status().0}
                        </button>
                    }
                })}
                <button type="button" class="bar-btn" data-testid="open-palette" title=tr("Palette de commandes (Ctrl+K)")
                    aria-label=tr("Palette de commandes") on:click=move |_| ws.palette_open.set(true)>{icons::search()}</button>
                <span class="tb-slot" class:hidden=move || !has_explorer(section.get())>
                    {panel_toggle(explorer_shown, "sidebar-toggle", explorer_title,
                        icons::panel_left().into_any(), move || ws.sidebar_collapsed.update(|c| *c = !*c))}
                </span>
                <span class="tb-slot" class:hidden=move || !on_plan()>
                    {panel_toggle(ws.drawer.into(), "dock-toggle", dock_title,
                        icons::panel_bottom().into_any(), move || ws.drawer.update(|o| *o = !*o))}
                    {panel_toggle(ws.context_open.into(), "context-toggle", inspector_title,
                        icons::panel_right().into_any(), move || ws.context_open.update(|o| *o = !*o))}
                </span>
            </div>
        </header>
    }
}

/// The bilingual sample-data warning, always readable in full (title, label).
const SYNTHETIC_FULL: &str =
    fr!("SYNTHETIC SAMPLE DATA \u{b7} DONN\u{c9}ES D'EXEMPLE SYNTH\u{c9}TIQUES");

/// The open drawing as a bin item: picture, name, resolved cables out of all
/// (a count ratio, no length).
fn project_card(
    name: String,
    resolved: usize,
    total: usize,
    thumb: Option<AnyView>,
) -> impl IntoView {
    let title = name.clone();
    view! {
        <section class="proj-card" aria-label=tr("Aper\u{e7}u du projet") data-testid="project-card">
            {thumb.map(|t| view! { <div class="pc-thumb">{t}</div> })}
            <div class="pc-row">
                <span class="pc-name" title=title data-testid="pc-project">{name}</span>
                <span class="mono muted" data-testid="pc-progress" title=format!("{resolved}/{total} {}", tr("c\u{e2}bles r\u{e9}solus"))>{format!("{resolved}/{total}")}</span>
            </div>
        </section>
    }
}

/// Explorer (left panel): the open drawing, then drawings and cables as a
/// tree, then its own actions. The top bar button hides it entirely; the state
/// lives in `Workspace`.
#[allow(clippy::too_many_arguments)]
fn sidebar(
    ws: Workspace,
    name: String,
    resolved: usize,
    total: usize,
    thumb: Option<AnyView>,
    on_import: Option<Callback<()>>,
    on_report: Option<Callback<()>>,
    objects: AnyView,
) -> impl IntoView {
    let collapsed = ws.sidebar_collapsed;
    let import_title = if on_import.is_some() {
        tr("Ouvrir un DWG ou DXF")
    } else {
        tr("Ouvrir un DWG ou DXF : pas de source de plans dans cette version")
    };
    view! {
        <aside class="sidebar" aria-label=tr("Explorateur")>
            <Show when=move || !collapsed.get()>
                <crate::pane_resize::PaneResize width=ws.sidebar_width edge=crate::pane_resize::Edge::Right
                    min=crate::pane_resize::SIDEBAR_MIN max=crate::pane_resize::SIDEBAR_MAX default=crate::pane_resize::SIDEBAR_DEFAULT
                    other=Signal::derive(move || if ws.context_open.get() { ws.context_width.get() } else { 0.0 })
                    label=tr("Redimensionner le menu lat\u{e9}ral") testid="sidebar-resize" />
            </Show>
            <div class="pane-head"><h2>{tr("Explorateur")}</h2></div>
            <div class="sb-body">
                {project_card(name, resolved, total, thumb)}
                {objects}
            </div>
            <div class="pane-foot" role="group" aria-label=tr("Actions rapides")>
                <button type="button" class="bar-btn" data-testid="qa-import" disabled=on_import.is_none()
                    title=import_title aria-label=tr("Ouvrir un DWG ou DXF")
                    on:click=move |_| if let Some(cb) = on_import { cb.run(()) }>{icons::folder()}</button>
                {on_report.map(|cb| view! {
                    <button type="button" class="bar-btn" data-testid="qa-report"
                        title=tr("Exporter le rapport : CSV, Excel ou PDF") aria-label=tr("Exporter le rapport")
                        on:click=move |_| cb.run(())>{icons::download()}</button>
                })}
            </div>
        </aside>
    }
}

/// Bottom workspace bar (after a video editor's page bar): one button per
/// workspace, icon over label. Same `tab-*` test ids as the former top tabs.
fn workspace_bar(section: RwSignal<Section>) -> impl IntoView {
    // Last page shown in each workspace, so coming back lands where you were.
    let last = StoredValue::new(Space::ALL.map(|s| s.sections()[0]));
    let tabs = Space::ALL
        .into_iter()
        .enumerate()
        .map(|(at, s)| {
            view! {
                <button type="button" data-testid=format!("tab-{s:?}").to_lowercase()
                    aria-current=move || (Space::of(section.get()) == Some(s)).then_some("page")
                    on:click=move |_| {
                        // Remember the page being left, then open the last one used here.
                        let cur = section.get_untracked();
                        if let Some(from) = Space::of(cur).and_then(|sp| Space::ALL.iter().position(|x| *x == sp)) {
                            last.update_value(|l| l[from] = cur);
                        }
                        section.set(last.with_value(|l| l[at]));
                    }>
                    {space_icon(s)}
                    <span>{space_label(s)}</span>
                </button>
            }
        })
        .collect_view();
    view! { <nav class="wsbar" aria-label=tr("Espaces de travail")>{tabs}</nav> }
}

/// Pages of the current workspace, when it has more than one.
fn sub_tabs(section: RwSignal<Section>) -> impl IntoView {
    move || {
        let sp = Space::of(section.get())?;
        let list = sp.sections();
        if list.len() < 2 {
            return None;
        }
        let items = list
            .iter()
            .map(|s| {
                let s = *s;
                view! {
                    <button type="button" data-testid=format!("subtab-{s:?}").to_lowercase()
                        aria-current=move || (section.get() == s).then_some("page")
                        on:click=move |_| section.set(s)>{tab_label(s)}</button>
                }
            })
            .collect_view();
        Some(
            view! { <nav class="subtabs" aria-label=tr("Pages de l'espace de travail")>{items}</nav> },
        )
    }
}

/// Bottom bar, after a video editor's page bar: the application and its
/// engine left, the workspaces in the middle, Settings right.
fn page_bar(section: RwSignal<Section>, engine: Option<String>) -> impl IntoView {
    view! {
        <footer class="pagebar">
            <div class="pb-brand">
                <span class="logo" aria-hidden="true">{icons::brand()}</span>
                <h1>{tr("StageBay")}</h1>
                <span class="muted" data-testid="engine-version">{engine.map(|v| format!("{} {v}", tr("Moteur")))}</span>
            </div>
            {workspace_bar(section)}
            <div class="pb-status">
                <button type="button" class="bar-btn" data-testid="open-settings" aria-label=tr("R\u{e9}glages") title=tr("R\u{e9}glages")
                    aria-current=move || (section.get() == Section::Settings).then_some("page")
                    on:click=move |_| section.set(Section::Settings)>{icons::gear()}</button>
            </div>
        </footer>
    }
}

/// Bar under the plan, where an editor keeps the timecode: the length of the
/// selected cable left (core value), zoom in the middle, the cursor, the
/// "Vue" menu and the project total right.
fn viewer_bar(
    ws: Workspace,
    drawing_open: bool,
    selected: Signal<Option<String>>,
    all: StoredValue<Vec<RouteEntry>>,
    summary: Option<TakeoffSummaryDto>,
) -> impl IntoView {
    use crate::keymap::Action;
    use crate::palette::CommandId;
    use crate::workspace::{aria_keys, keyed_title};
    let units = ws.units;
    let readout = move || {
        let id = selected.get()?;
        let e = all.with_value(|v| v.iter().find(|e| e.route_id == id).cloned())?;
        let um = e
            .result
            .required_length_um
            .filter(|_| shows_resolved(&e.result));
        Some(match um {
            Some(v) => view! { <span class="ro-value">{crate::format::format_length(v, units.get())}</span> }.into_any(),
            None => view! { <span class="ro-value unresolved">{unresolved()}</span> }.into_any(),
        })
    };
    let total = summary.filter(|s| s.resolved_count > 0).map(|s| {
        view! {
            <span class="vb-total" data-testid="viewer-total" title=tr("Total r\u{e9}solu")>
                {move || match s.total_required_resolved_um {
                    Some(v) => crate::format::format_length(v, units.get()),
                    None => tr("D\u{c9}PASSEMENT 2^53 \u{b5}m").to_string(),
                }}
            </span>
        }
    });
    let zoom_text = move || {
        if drawing_open {
            format!("{:.0} %", ws.zoom.get() * 100.0)
        } else {
            "\u{2014}".to_string()
        }
    };
    let fit = Action::Command(CommandId::FitDrawing);
    view! {
        <div class="viewer-bar" data-testid="viewer-bar">
            <div class="readout" data-testid="viewer-readout" role="status">{readout}</div>
            <div class="vb-zoom" class:hidden=!drawing_open role="group" aria-label=tr("Zoom du plan")>
                <button type="button" class="bar-btn" data-testid="zoom-out" disabled=!drawing_open aria-label=tr("Zoom \u{2212}")
                    title=keyed_title(ws, tr("Zoom \u{2212}"), Action::ZoomOut) aria-keyshortcuts=aria_keys(ws, Action::ZoomOut)
                    on:click=move |_| ws.zoom_request.set(Some(1.0 / crate::canvas::ZOOM_STEP))>{icons::minus()}</button>
                <span class="mono" data-testid="pill-zoom" title=tr("Zoom d'affichage du plan (100 % = dessin ajust\u{e9})")>{zoom_text}</span>
                <button type="button" class="bar-btn" data-testid="zoom-in" disabled=!drawing_open aria-label=tr("Zoom +")
                    title=keyed_title(ws, tr("Zoom +"), Action::ZoomIn) aria-keyshortcuts=aria_keys(ws, Action::ZoomIn)
                    on:click=move |_| ws.zoom_request.set(Some(crate::canvas::ZOOM_STEP))>{icons::plus()}</button>
                <button type="button" class="bar-btn" data-testid="zoom-fit" disabled=!drawing_open aria-label=tr("Ajuster au dessin")
                    title=keyed_title(ws, tr("Ajuster au dessin"), fit) aria-keyshortcuts=aria_keys(ws, fit)
                    on:click=move |_| ws.fit_request.set(true)>{icons::fit()}</button>
            </div>
            <div class="vb-right">
                <span class="mono vb-coords" data-testid="pill-coords" title=tr("Position du curseur sur le plan, en unit\u{e9}s du dessin")>
                    {move || match ws.cursor.get() {
                        Some([x, y]) if drawing_open => format!("{x:.1}, {y:.1}"),
                        _ => String::new(),
                    }}
                </span>
                {view_menu(ws)}
                {total}
            </div>
        </div>
    }
}

/// "Vue" menu of the viewer bar: display units and equipment tags.
fn view_menu(ws: Workspace) -> impl IntoView {
    let units = ws.units;
    let show_tags = ws.show_tags;
    let view_open = ws.view_open;
    view! {
        <div class="pop-wrap vue-wrap">
            <button type="button" class="linklike" data-testid="vue-toggle" aria-haspopup="true"
                title=tr("Options d'affichage")
                aria-expanded=move || view_open.get().to_string()
                on:click=move |_| view_open.update(|o| *o = !*o)>
                <span data-testid="pill-units">{move || units.get().label()}</span>{icons::chevron_down()}
            </button>
            <div class="popover up vue-pop" data-testid="vue-popover" role="group" aria-label=tr("Options d'affichage")
                class:hidden=move || !view_open.get()>
                <p class="eyebrow">{tr("Unit\u{e9}s d'affichage")}</p>
                <UnitControl units=units />
                <label class="vue-opt">
                    <input type="checkbox" data-testid="toggle-tags"
                        prop:checked=move || show_tags.get()
                        on:change=move |ev| show_tags.set(event_target_checked(&ev)) />
                    {tr("\u{c9}tiquettes des \u{e9}quipements")}
                </label>
            </div>
        </div>
    }
}

/// Screen body. `synthetic` shows the SYNTHETIC SAMPLE DATA chip.
///
/// Slots for the drawing workspace: `tools` (tool ribbon), `plan` (canvas),
/// `inventory` (layers/blocks in the details panel), `object_panel` (details
/// for a selected drawing object), `thumb` (mini plan of the project card)
/// and `on_import` (the "Ouvrir un DWG ou DXF" quick action).
#[component]
pub fn AppView(
    entries: Vec<RouteEntry>,
    synthetic: bool,
    error: Option<String>,
    #[prop(optional)] summary: Option<TakeoffSummaryDto>,
    #[prop(optional)] project: Option<String>,
    #[prop(optional)] toolbar: Option<AnyView>,
    /// Replaces the "Plan CAO 2D" placeholder when a drawing is open.
    #[prop(optional)]
    plan: Option<AnyView>,
    /// Replaces the CAD layer/block placeholders when a drawing is open.
    #[prop(optional)]
    inventory: Option<AnyView>,
    /// Route selected first (default: none, the cable list shows).
    #[prop(optional)]
    initial_selected: Option<String>,
    /// Shared workspace state (created here when absent).
    #[prop(optional)]
    ws: Option<Workspace>,
    /// Active section (created here when absent; default Drawings).
    #[prop(optional)]
    section: Option<RwSignal<Section>>,
    /// Tool ribbon of the drawing workspace.
    #[prop(optional)]
    tools: Option<AnyView>,
    /// Details panel for `Selection::Object(id)`.
    #[prop(optional)]
    object_panel: Option<Callback<String, AnyView>>,
    /// Mini plan for the project card.
    #[prop(optional)]
    thumb: Option<AnyView>,
    /// "Ouvrir un DWG ou DXF" quick action (absent: the button is disabled).
    #[prop(optional)]
    on_import: Option<Callback<()>>,
    /// Stock inventory handles: settings card and route cable type.
    #[prop(optional)]
    stock: Option<InventoryCtl>,
    /// Saved-project handles (desktop build): notes, delete, slack, export.
    #[prop(optional)]
    project_ctl: Option<ProjectCtl>,
    /// Registered drawing of the open project (the `project` prop is then
    /// the project, not a drawing).
    #[prop(optional)]
    drawing_name: Option<String>,
) -> impl IntoView {
    let ws = ws.unwrap_or_default();
    let has_plan = plan.is_some();
    let section = section.unwrap_or_else(|| RwSignal::new(Section::default()));
    // A page that needs a project sends the reader to the project page.
    provide_context(section);
    if let Some(id) = initial_selected.filter(|id| entries.iter().any(|e| &e.route_id == id)) {
        ws.selection.set(Selection::Route(id));
    }
    let selected = Signal::derive(move || match ws.selection.get() {
        Selection::Route(id) => Some(id),
        _ => None,
    });
    // A route that no longer exists (undo, another project) is not selected.
    let stale = ws.selection.with_untracked(
        |s| matches!(s, Selection::Route(id) if !entries.iter().any(|e| &e.route_id == id)),
    );
    if stale {
        ws.selection.set(Selection::None);
    }
    let units = ws.units;
    let tab = ws.tab;
    let drawer = ws.drawer;
    let search = ws.search;
    let view_open = ws.view_open;
    let search_ref = NodeRef::<leptos::html::Input>::new();
    let list = entries.clone();
    let table = entries.clone();
    let all = StoredValue::new(entries);
    let margins = StoredValue::new(summary.clone().map(|s| s.margins).unwrap_or_default());
    let engine = all.with_value(|v| v.first().map(|e| e.result.engine_version.clone()));
    let (resolved, total) = all.with_value(|v| {
        let n = v.iter().filter(|e| shows_resolved(&e.result)).count();
        (n, v.len())
    });
    let current = move || {
        let sel = selected.get()?;
        all.with_value(|v| v.iter().find(|e| e.route_id == sel).cloned())
    };
    let select = Callback::new(move |id| ws.selection.set(Selection::Route(id)));
    // From the takeoff page: the cable opens on the plan, framed.
    let focus = Callback::new(move |id: String| {
        ws.selection.set(Selection::Route(id.clone()));
        ws.focus_route.set(Some(id));
        section.set(Section::Drawings);
    });
    // Validation panel: take the operator where the issue is fixed.
    let on_fix = Callback::new(move |i: cablepath_app_dto::ValidationIssueDto| {
        let id = i.object_id.clone().unwrap_or_default();
        match i.fix.as_str() {
            "open_route" if !id.is_empty() => focus.run(id),
            "trace_line" if !id.is_empty() => match project_ctl {
                Some(c) => c.on_trace_planned.run(id),
                None => section.set(Section::Drawings),
            },
            "open_takeoff" => {
                search.set(id);
                section.set(Section::Takeoff);
            }
            "open_settings" => section.set(Section::Settings),
            "open_drawing" | "open_route" | "trace_line" => section.set(Section::Drawings),
            _ => {}
        }
    });

    // Command palette (spec §11): what it knows and what each item does.
    let palette_ctx = Signal::derive(move || crate::palette::PaletteContext {
        project_open: project_ctl.is_some_and(|c| c.open.get()),
        drawing_open: match project_ctl {
            Some(c) => c.export_ready.get(),
            None => has_plan,
        },
        selected_route: selected.get(),
        ticked: ws.takeoff_selection.with(Vec::len),
        can_import: on_import.is_some(),
        can_undo: ws.edit_undo.get().is_some_and(|(_, can)| can.get()),
    });
    let palette_cables = Signal::stored(all.with_value(|v| {
        v.iter()
            .map(|e| crate::palette::CableHit {
                route_id: e.route_id.clone(),
                from: e.from.clone(),
                to: e.to.clone(),
                cable_type: e.cable_type.clone(),
                traced: e.traced,
            })
            .collect::<Vec<_>>()
    }));
    let open_search = move || {
        section.set(Section::Drawings);
        drawer.set(true);
        #[cfg(target_arch = "wasm32")]
        set_timeout(
            move || {
                if let Some(input) = search_ref.get() {
                    let _ = input.focus();
                }
            },
            std::time::Duration::ZERO,
        );
    };
    let start_tool = move |tool: Tool| {
        section.set(Section::Drawings);
        if ws.tool.get_untracked() != tool {
            ws.calib.set(Vec::new());
            ws.pick_cursor.set(None);
        }
        ws.tool.set(tool);
    };
    // Text in the palette's search box (also set when a key runs a command
    // that cannot run now, so the palette shows why).
    let palette_query = RwSignal::new(String::new());
    let on_palette = Callback::new(move |item: crate::palette::PaletteItem| {
        use crate::palette::{CommandId as C, PaletteItem};
        match item {
            PaletteItem::Cable(h) if h.traced => focus.run(h.route_id),
            PaletteItem::Cable(h) => {
                search.set(h.route_id);
                section.set(Section::Takeoff);
            }
            PaletteItem::Command { id, .. } => match id {
                C::NewRoute => start_tool(Tool::Route),
                C::Calibrate => start_tool(Tool::Calibrate),
                C::FitDrawing => {
                    section.set(Section::Drawings);
                    ws.fit_request.set(true);
                }
                C::FrameRoute => {
                    if let Some(id) = selected.get_untracked() {
                        focus.run(id);
                    }
                }
                C::AssignCable => match selected.get_untracked() {
                    Some(id) => focus.run(id),
                    None => section.set(Section::Takeoff),
                },
                C::FindCable => open_search(),
                C::OpenPlans => section.set(Section::Drawings),
                C::OpenTakeoff => section.set(Section::Takeoff),
                C::OpenLibrary => section.set(Section::Library),
                C::OpenReports | C::ExportSchedule => section.set(Section::Reports),
                C::OpenSettings => section.set(Section::Settings),
                C::ImportPullSheet => {
                    ws.settings_tab.set(2);
                    section.set(Section::Settings);
                }
                C::OpenProjects => section.set(Section::Projects),
                C::OpenOverview => section.set(Space::Project.sections()[0]),
                C::OpenEquipment => section.set(Section::Equipment),
                C::OpenSignalFlow => section.set(Section::SystemDesign),
                C::OpenVideoLed => section.set(Section::VideoLed),
                C::OpenNetwork => section.set(Section::IpList),
                C::OpenDocumentation => section.set(Space::Documentation.sections()[0]),
                C::ShowShortcuts => ws.help_open.set(true),
                C::UndoRoute => {
                    if let Some((undo, can)) = ws.edit_undo.get_untracked()
                        && can.get_untracked()
                    {
                        section.set(Section::Drawings);
                        undo.run(());
                    }
                }
                C::ValidateProject => section.set(Section::Validation),
                C::ImportDrawing => {
                    section.set(Section::Drawings);
                    if let Some(f) = on_import {
                        f.run(());
                    }
                }
                C::Measure
                | C::DuplicateRoute
                | C::SplitRoute
                | C::MergeRoutes
                | C::SaveProject => {}
            },
        }
    });
    let palette = view! {
        <crate::palette::CommandPalette open=ws.palette_open ctx=palette_ctx cables=palette_cables
            recent=ws.palette_recent on_run=on_palette keymap=Signal::from(ws.keymap)
            query=palette_query />
    };
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (open_search, view_open);

    #[cfg(target_arch = "wasm32")]
    {
        use leptos::wasm_bindgen::JsCast;
        // Global keys from the keymap (stage 11b): the palette, the sidebar
        // and any palette command given a key. Plan keys live in the plan.
        // Escape closes the "Vue" menu.
        let handle = window_event_listener(leptos::ev::keydown, move |ev| {
            use crate::keymap::{Action, Chord, Scope, dispatch};
            use crate::palette::{PaletteItem, availability};
            // `default_prevented`: the key was already used (the Réglages
            // card took it as a new shortcut).
            if ws.key_capture.get_untracked() || ev.default_prevented() {
                return;
            }
            // The shortcut list has its own keys (search box, Escape).
            if ws.help_open.get_untracked() {
                return;
            }
            let open = ws.palette_open.get_untracked();
            if !open && ev.key() == "Escape" && view_open.get_untracked() {
                // Consumed: the workspace handler must not also deselect.
                ev.prevent_default();
                view_open.set(false);
                return;
            }
            let ctrl = ev.ctrl_key() || ev.meta_key();
            let Some(chord) =
                Chord::from_key_event(&ev.key(), &ev.code(), ctrl, ev.alt_key(), ev.shift_key())
            else {
                return;
            };
            let typing = crate::workspace::typing_in_field(&ev);
            let Some(action) = ws
                .keymap
                .with_untracked(|km| dispatch(km, &chord, typing, true, open))
                .filter(|a| a.scope() == Scope::Global)
            else {
                // A key the registry does not know may be a cue's own hotkey
                // (Triggers tab). Plain keys never fire while typing.
                let free = ws.keymap.with_untracked(|km| km.resolve(&chord).is_none());
                if free
                    && !open
                    && !(typing && !(chord.ctrl || chord.alt))
                    && crate::show_run::ShowRunner::of_window().hotkey(&chord.to_text())
                {
                    ev.prevent_default();
                }
                return;
            };
            ev.prevent_default();
            match action {
                Action::Palette => {
                    ws.view_open.set(false);
                    ws.palette_open.update(|o| *o = !*o);
                }
                Action::ToggleSidebar => ws.sidebar_collapsed.update(|c| *c = !*c),
                Action::NextSpace | Action::PrevSpace => {
                    let step = if action == Action::NextSpace {
                        1
                    } else {
                        Space::ALL.len() - 1
                    };
                    let at = Space::of(section.get_untracked())
                        .and_then(|sp| Space::ALL.iter().position(|x| *x == sp));
                    let to = at.map_or(0, |i| (i + step) % Space::ALL.len());
                    ws.view_open.set(false);
                    section.set(Space::ALL[to].sections()[0]);
                }
                Action::NextDrawing | Action::PrevDrawing => {
                    // Same guard as a click on a tab: nothing while a project
                    // call runs (a trace, an edit or a calibration is cancelled
                    // by the switch itself).
                    if let Some(ctl) = project_ctl.filter(|c| !c.busy.get_untracked()) {
                        let step = if action == Action::NextDrawing { 1 } else { -1 };
                        let to = ctl
                            .drawings
                            .with_untracked(|l| crate::drawing_tabs::neighbour(l, step));
                        if let Some(id) = to {
                            ctl.on_activate_drawing.run(id);
                        }
                    }
                }
                Action::Command(id) => match availability(id, &palette_ctx.get_untracked()) {
                    Ok(()) => {
                        ws.palette_recent
                            .update(|r| *r = crate::palette::push_recent(r, id));
                        on_palette.run(PaletteItem::Command {
                            id,
                            available: Ok(()),
                            recent: false,
                        });
                    }
                    // Cannot run here: open the palette on it, with its reason.
                    Err(_) => {
                        palette_query.set(id.command().label.to_string());
                        ws.view_open.set(false);
                        ws.palette_open.set(true);
                    }
                },
                _ => {}
            }
        });
        // A click outside the "Vue" menu closes it.
        let click = window_event_listener(leptos::ev::click, move |ev| {
            let inside = ev
                .target()
                .and_then(|t| t.dyn_into::<leptos::web_sys::Element>().ok())
                .is_some_and(|el| el.closest(".vue-wrap").ok().flatten().is_some());
            if !inside {
                view_open.set(false);
            }
        });
        on_cleanup(move || {
            handle.remove();
            click.remove();
        });
    }

    let (project_name, drawing) = match project.filter(|p| !p.is_empty()) {
        Some(p) if is_drawing_name(&p) => (None, Some(p)),
        other => (other, None),
    };
    let drawing = drawing_name.or(drawing);
    let saved = project_ctl.is_some_and(|c| c.open.get_untracked());
    let go_reports = project_ctl.map(|_| Callback::new(move |()| section.set(Section::Reports)));
    let project_path = project_name.clone();
    let project_name = project_name.unwrap_or_else(|| {
        if synthetic {
            tr("\u{c9}chantillon synth\u{e9}tique int\u{e9}gr\u{e9}").into()
        } else {
            tr("Aucun projet").into()
        }
    });
    let drawing_open = drawing.is_some();
    let has_toolbar = toolbar.is_some();
    let dash_project = project_name.clone();
    let dash_drawing = drawing.clone();
    let dash_summary = summary.clone();
    let resolved_total = summary.as_ref().map_or((resolved, total), |s| {
        (s.resolved_count as usize, s.route_count as usize)
    });
    let units_signal: Signal<UnitMode> = units.into();
    let at = move |s: Section| move || section.get() != s;
    let context = view! {
        <aside class="context" class:hidden=move || !ws.context_open.get() aria-label=tr("Inspecteur")>
            <crate::pane_resize::PaneResize width=ws.context_width edge=crate::pane_resize::Edge::Left
                min=crate::pane_resize::CONTEXT_MIN max=crate::pane_resize::CONTEXT_MAX default=crate::pane_resize::CONTEXT_DEFAULT
                other=Signal::derive(move || if ws.sidebar_collapsed.get() { 0.0 } else { ws.sidebar_width.get() })
                label=tr("Redimensionner le panneau de d\u{e9}tails") testid="context-resize" />
            <div class="ctx-head">
                <h2>{tr("Inspecteur")}</h2>
                {move || (ws.selection.get() != Selection::None).then(|| view! {
                    <button type="button" class="btn icon-btn" data-testid="ctx-back"
                        aria-label=tr("Fermer le d\u{e9}tail") title=tr("Fermer (\u{c9}chap)")
                        on:click=move |_| ws.selection.set(Selection::None)>{icons::close()}</button>
                })}
            </div>
            <div class="ctx-body">
                <div class="ctx-plan" class:hidden=move || current().is_some() || matches!(ws.selection.get(), Selection::Object(_))>
                    <RouteList entries=list selected=selected on_select=select filter=Signal::from(search) units=units_signal />
                    {inventory}
                </div>
                {move || match (current(), ws.selection.get()) {
                    (Some(e), _) => {
                        let m = margins.with_value(|v| v.iter().find(|m| m.route_id == e.route_id).map(|m| m.margin_um));
                        view! { <RouteDetails entry=e units=units.get() margin_um=m tab=tab inventory=stock project=project_ctl /> }.into_any()
                    }
                    (None, Selection::Object(id)) => match object_panel {
                        Some(cb) => cb.run(id),
                        None => ().into_any(),
                    },
                    _ => ().into_any(),
                }}
            </div>
            {project_ctl.map(|ctl| view! {
                <details class="ctx-export">
                    <summary>{icons::download()}<span>{tr("Exporter")}</span></summary>
                    <ExportAside ctl=ctl />
                </details>
            })}
        </aside>
    }.into_any();
    let rail = view! {
        <div class="rail" role="toolbar" aria-orientation="vertical" aria-label=tr("Outils du plan") data-testid="tool-slot">{tools}</div>
    }
    .into_any();
    let centre = view! {
        // Focusable by click only: the panel in use is outlined.
        <div class="ws-centre" tabindex="-1">
            {project_ctl.map(|ctl| view! { <crate::drawing_tabs::DrawingTabs ctl=ctl /> })}
            <div class="plan">
                {match plan {
                    Some(p) => p,
                    None => view! {
                        <div class="empty">
                            <p>{tr("Aucun dessin ouvert")}</p>
                            {on_import.map(|cb| view! {
                                <button type="button" class="btn primary" data-testid="viewer-open-drawing" on:click=move |_| cb.run(())>
                                    {tr("Ouvrir un DWG ou DXF")}
                                </button>
                            })}
                        </div>
                    }.into_any(),
                }}
            </div>
        </div>
        {viewer_bar(ws, drawing_open, selected, all, summary.clone())}
    }.into_any();
    let workspace = view! {
        <div class="section ws-wrap" class:hidden=at(Section::Drawings)>
            <div class="ws">
                {rail}
                {centre}
                {context}
                <TakeoffPanel summary=summary entries=table units=units_signal open=drawer height=ws.dock_height tab=ws.bottom_tab
                    on_select=select selected=selected filter=ws.filter search=search search_ref=search_ref
                    on_export=go_reports
                    issues=project_ctl.filter(|c| c.open.get_untracked()).map(|c| c.takeoff.issues) />
            </div>
        </div>
    }.into_any();
    let bar_project = project_name.clone();
    let bar_drawing = drawing.clone();
    let side_drawing = drawing.clone();
    let objects = crate::sidebar_objects::project_objects(
        section,
        side_drawing.clone(),
        project_ctl,
        all.with_value(|v| {
            v.iter()
                .map(|e| (e.route_id.clone(), shows_resolved(&e.result)))
                .collect()
        }),
        all.with_value(|v| crate::schedule_tabs::group_by_type(v)),
        selected,
        focus,
    )
    .into_any();
    let side = sidebar(
        ws,
        side_drawing.unwrap_or(project_name),
        resolved_total.0,
        resolved_total.1,
        thumb,
        on_import,
        go_reports,
        objects,
    )
    .into_any();
    let issues = project_ctl
        .filter(|c| c.open.get_untracked())
        .map(|c| Signal::from(c.validation));
    let top = top_bar(
        ws,
        bar_project,
        bar_drawing,
        synthetic,
        section,
        saved,
        issues,
    )
    .into_any();
    let pages = page_bar(section, engine).into_any();
    // `open` is set again on every save, and a plain signal notifies even for an equal value: reading
    // it in the section switch below rebuilt the page after each edit and reset its tabs and forms.
    // The memo only changes when the project really opens or closes.
    let led_open = Memo::new(move |_| project_ctl.is_some_and(|c| c.open.get()));
    let sections = move || {
        match section.get() {
        Section::Drawings => ().into_any(),
        Section::Projects => view! {
            <ProjectsSection project=dash_project.clone() project_path=project_path.clone() drawing=dash_drawing.clone()
                summary=dash_summary.clone() units=units_signal has_toolbar=has_toolbar
                intake=project_ctl.filter(|_| led_open.get()) />
        }.into_any(),
        Section::Takeoff => view! {
            <TakeoffSection entries=all.get_value() units=units_signal selected=selected on_select=focus project=project_ctl
                search=search filter=ws.filter selection=ws.takeoff_selection types=stock.map(|s| s.choices()).unwrap_or_default()
                group_by=ws.takeoff_group collapsed=ws.takeoff_collapsed />
        }.into_any(),
        Section::Library => {
            let ctl = project_ctl.map(|c| c.library).filter(|c| c.open.get());
            view! { <crate::library_ui::LibrarySection ctl=ctl /> }.into_any()
        }
        Section::Stock => {
            let open = Signal::derive(move || project_ctl.is_some_and(|c| c.open.get()));
            view! { <crate::stock_ui::StockSection open=open /> }.into_any()
        }
        Section::Equipment => {
            let open = Signal::derive(move || project_ctl.is_some_and(|c| c.open.get()));
            view! { <crate::equipment_ui::EquipmentSection open=open /> }.into_any()
        }
        Section::Reports => view! { <ReportsSection entries=all.get_value() units=units_signal project=project_ctl /> }.into_any(),
        Section::Validation => {
            let open = project_ctl.filter(|c| c.open.get());
            let issues = open.map(|c| Signal::from(c.validation));
            match open.map(|c| c.review) {
                Some(review) => view! { <crate::validation_ui::ValidationSection issues=issues on_fix=on_fix review=review /> }.into_any(),
                None => view! { <crate::validation_ui::ValidationSection issues=issues on_fix=on_fix /> }.into_any(),
            }
        }
        Section::Cues => view! { <crate::cue_ui::CuesSection ctl=project_ctl.filter(|_| led_open.get()) /> }.into_any(),
        Section::Lighting => view! { <crate::lighting_ui::LightingSection ctl=project_ctl.filter(|_| led_open.get()) units=units_signal /> }.into_any(),
        Section::Live => view! { <crate::live_ui::LiveSection ctl=project_ctl.filter(|_| led_open.get()) /> }.into_any(),
        Section::LiveOps => view! { <crate::liveops_ui::LiveOpsSection ctl=project_ctl.filter(|_| led_open.get()) /> }.into_any(),
        Section::SystemDesign => view! { <crate::concept_ui::SystemDesign ctl=project_ctl.filter(|c| c.open.get()) /> }.into_any(),
        Section::Gear => view! { <crate::gear_ui::GearSection ctl=project_ctl.filter(|_| led_open.get()) /> }.into_any(),
        Section::Rigging => view! { <crate::rigging_ui::RiggingSection ctl=project_ctl.filter(|_| led_open.get()) units=units_signal /> }.into_any(),
        Section::Racks => view! { <crate::rack_ui::RacksSection ctl=project_ctl.filter(|_| led_open.get()) /> }.into_any(),
        Section::GearList => view! { <crate::gearlist_ui::GearListSection ctl=project_ctl.filter(|_| led_open.get()) /> }.into_any(),
        Section::IpList => view! { <crate::ip_ui::IpSection ctl=project_ctl.filter(|_| led_open.get()) /> }.into_any(),
        Section::Sources => view! { <crate::sources_ui::SourcesSection ctl=project_ctl.filter(|_| led_open.get()) /> }.into_any(),
        Section::DmxMonitor => view! { <crate::dmxmon_ui::DmxMonitorSection ctl=project_ctl.filter(|_| led_open.get()) /> }.into_any(),
        Section::VideoLed => view! { <crate::ledwall_ui::VideoLedWorkspace ctl=project_ctl.filter(|_| led_open.get()) /> }.into_any(),
        Section::MediaServer => view! { <crate::media_server_ui::MediaServerWorkspace ctl=project_ctl.filter(|_| led_open.get()) /> }.into_any(),
        Section::Audio => view! { <crate::audio_ui::AudioWorkspace ctl=project_ctl.filter(|_| led_open.get()) /> }.into_any(),
        Section::Production => {
            let open = Signal::derive(move || project_ctl.is_some_and(|c| c.open.get()));
            view! { <crate::production_ui::ProductionSection open=open /> }.into_any()
        }
        Section::Checks => {
            let open = Signal::derive(move || project_ctl.is_some_and(|c| c.open.get()));
            view! { <crate::checks_ui::ChecksSection open=open /> }.into_any()
        }
        Section::Settings => view! { <SettingsSection units=units stock=stock project=project_ctl keys=Some(ws) /> }.into_any(),
    }
    };
    let main = view! {
        <div class="main">
            {error.map(|e| view! { <p role="alert" class="blockers app-error">{e}</p> })}
            {sub_tabs(section)}
            <div class="cmd-strip" class:hidden=move || !matches!(section.get(), Section::Drawings | Section::Projects)>{toolbar}</div>
            // The drawing workspace stays mounted (hidden) while another
            // section shows, so the canvas and its state are not rebuilt.
            {workspace}
            {sections}
        </div>
    }.into_any();
    view! {
        <div class="cc" class:sb-collapsed=move || ws.sidebar_collapsed.get()
            class:live-mode=move || section.get() == Section::Live
            class:no-side=move || !has_explorer(section.get())
            class:edit=move || section.get() == Section::Drawings
            class:no-ctx=move || !ws.context_open.get()
            data-text=move || crate::typography::signal().get().code()
            style:--sb-w=move || format!("{:.0}px", ws.sidebar_width.get())
            style:--ctx-w=move || format!("{:.0}px", ws.context_width.get())>
            {top}
            {side}
            {main}
            {pages}
            {palette}
            <crate::shortcut_help::ShortcutHelp open=ws.help_open keymap=Signal::from(ws.keymap)
                cx=Signal::derive(move || crate::shortcut_help::HelpContext {
                    on_plan: section.get() == Section::Drawings,
                    palette: palette_ctx.get(),
                }) />
            <crate::ctx_menu::ContextMenu ws=ws section=section ctl=project_ctl focus=focus cables=all />
        </div>
    }
}
