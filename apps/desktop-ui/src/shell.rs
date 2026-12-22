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
        <section aria-label=tr("Projet") class="project-toolbar project-file">
            <label>
                <span class="eyebrow">{tr("Projet (.cablepath)")}</span>
                <input
                    type="text"
                    class="mono"
                    data-testid="project-path"
                    placeholder=tr("Chemin absolu du projet, se terminant par .cablepath")
                    value=path.get_untracked()
                    prop:value=move || path.get()
                    on:input=move |ev| set_path.set(event_target_value(&ev))
                />
            </label>
            {button(ProjectAction::New, tr("Nouveau projet"))}
            {button(ProjectAction::Open, tr("Ouvrir"))}
            {button(ProjectAction::SaveDemo, tr("Enregistrer la d\u{e9}mo synth\u{e9}tique"))}
            <p class="muted small" data-testid="active-project">
                {move || match active_path.get() {
                    Some(p) => format!("{} : {p}", tr("Projet actif")),
                    None => tr("Projet actif : \u{e9}chantillon synth\u{e9}tique int\u{e9}gr\u{e9} (non enregistr\u{e9})").to_string(),
                }}
            </p>
            {move || error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="project-error">{e}</p> })}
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
        Section::Dashboard => tr("Accueil"),
        Section::Projects => tr("Projet"),
        Section::Drawings => tr("Plans"),
        Section::Takeoff => tr("Takeoff c\u{e2}bles"),
        Section::Library => tr("Biblioth\u{e8}que"),
        Section::Reports => tr("Rapports"),
        Section::Validation => tr("Validation"),
        Section::Cues => tr("Cues"),
        Section::Live => tr("En direct"),
        Section::Settings => tr("R\u{e9}glages"),
        Section::SystemDesign => tr("Conception du syst\u{e8}me"),
        Section::Gear => tr("\u{c9}quipement et patch"),
        Section::VideoLed => tr("Vid\u{e9}o et LED"),
        Section::MediaServer => tr("Serveur m\u{e9}dia"),
        Section::Audio => tr("Audio"),
        Section::Network => tr("R\u{e9}seau"),
        Section::Documentation => tr("Documentation"),
        Section::Production => tr("Production"),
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

/// A toolbar button that shows or hides one docked panel.
fn panel_toggle(
    shown: Signal<bool>,
    testid: &'static str,
    label: &'static str,
    title: Signal<String>,
    icon: AnyView,
    on_click: impl Fn() + 'static,
) -> impl IntoView {
    view! {
        <button type="button" class="panel-toggle" data-testid=testid title=title
            aria-expanded=move || shown.get().to_string()
            on:click=move |_| on_click()>
            {icon}<span class="pt-label">{label}</span>
        </button>
    }
}

/// Toolbar under the menus, after a video editor's: panel buttons and the
/// pages of the workspace left, the project in the middle, states and the
/// inspector button right. It says what is true now, never the design's
/// target state: the save text is honest about routes kept in memory only.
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
    let drawing_title = drawing.clone();
    let drawing_class = if drawing.is_some() {
        "name"
    } else {
        "name none"
    };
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
            <div class="tb-left">
                {panel_toggle(explorer_shown, "sidebar-toggle", tr("Explorateur"), explorer_title,
                    icons::panel_left().into_any(), move || ws.sidebar_collapsed.update(|c| *c = !*c))}
                <span class="tb-slot" class:hidden=move || !on_plan()>
                    {panel_toggle(ws.drawer.into(), "dock-toggle", tr("Pistes"), dock_title,
                        icons::panel_bottom().into_any(), move || ws.drawer.update(|o| *o = !*o))}
                </span>
                {sub_tabs(section)}
            </div>
            <div class="tb-title">
                <button type="button" class="proj-select" data-testid="project-select" title=project.clone()
                    aria-label=tr("Ouvrir la section Projets")
                    on:click=move |_| section.set(Section::Projects)>
                    <span class="name" data-testid="project-name">{crate::format::project_folder_name(&project).to_string()}</span>
                    {icons::chevron_down()}
                </button>
                <span class="crumb">
                    <span class=drawing_class data-testid="drawing-name" title=drawing_title>
                        {drawing.unwrap_or_else(|| tr("Aucun dessin").into())}
                    </span>
                </span>
                {if saved {
                    view! { <span class="save-state ok" data-testid="save-state" title=tr("Chaque modification est enregistr\u{e9}e dans le dossier du projet")>{tr("Enregistr\u{e9} dans le projet")}</span> }.into_any()
                } else {
                    view! { <span class="save-state" data-testid="save-state" title=tr("Les c\u{e2}bles trac\u{e9}s restent en m\u{e9}moire : aucune sauvegarde n'est faite")>{tr("Non enregistr\u{e9} \u{b7} en m\u{e9}moire")}</span> }.into_any()
                }}
            </div>
            <div class="tb-right">
                {synthetic.then(|| view! {
                    <span class="chip warn synthetic" role="note" title=tr(SYNTHETIC_FULL) aria-label=tr(SYNTHETIC_FULL)>
                        <span class="syn-long" aria-hidden="true">{tr(SYNTHETIC_FULL)}</span>
                        <span class="syn-short" aria-hidden="true">{tr("SYNTHETIC \u{b7} EXEMPLE")}</span>
                    </span>
                })}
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
                <span class="chip draft" title=tr("Les r\u{e9}visions fig\u{e9}es arrivent avec M1.5")>{tr("Brouillon \u{b7} non fig\u{e9}")}</span>
                <button type="button" class="panel-toggle" data-testid="open-palette" title=tr("Palette de commandes (Ctrl+K)")
                    aria-label=tr("Palette de commandes") on:click=move |_| ws.palette_open.set(true)>{icons::search()}</button>
                <span class="tb-slot" class:hidden=move || !on_plan()>
                    {panel_toggle(ws.context_open.into(), "context-toggle", tr("Inspecteur"), inspector_title,
                        icons::panel_right().into_any(), move || ws.context_open.update(|o| *o = !*o))}
                </span>
            </div>
        </header>
    }
}

/// The bilingual sample-data warning, always readable in full (title, label).
const SYNTHETIC_FULL: &str =
    fr!("SYNTHETIC SAMPLE DATA \u{b7} DONN\u{c9}ES D'EXEMPLE SYNTH\u{c9}TIQUES");

/// Navigation list of the sidebar: icon and label per section, plus Aide as a
/// disabled concept.
fn nav(_section: RwSignal<Section>) -> impl IntoView {
    view! {
        <nav class="sb-nav" aria-label=tr("Navigation")>
            <button type="button" disabled=true data-testid="rail-help"
                title=tr("Aide : \u{e0} venir")>
                {icons::help()}<span class="nav-label">{tr("Aide")}</span>
            </button>
        </nav>
    }
}

/// "Aperçu du projet": core counts only (a count ratio, no length).
fn project_card(
    project: String,
    drawing: Option<String>,
    resolved: usize,
    total: usize,
    thumb: Option<AnyView>,
) -> impl IntoView {
    let status = if total == 0 {
        view! { <span class="chip concept" data-testid="pc-status">{tr("Aucun c\u{e2}ble")}</span> }
            .into_any()
    } else if resolved == total {
        view! { <span class="chip ok" data-testid="pc-status">{tr("r\u{e9}solus")}</span> }
            .into_any()
    } else {
        view! { <span class="chip warn" data-testid="pc-status">{format!("{} {}", total - resolved, tr("non r\u{e9}solu(s)"))}</span> }
            .into_any()
    };
    let project_title = project.clone();
    view! {
        <section class="proj-card" aria-label=tr("Aper\u{e7}u du projet") data-testid="project-card">
            <div class="pc-thumb">
                {thumb.unwrap_or_else(|| view! { <span class="pc-empty" title=tr("Aucun plan ouvert")>{icons::map()}</span> }.into_any())}
            </div>
            <p class="pc-name mono" title=project_title data-testid="pc-project">{project}</p>
            {drawing.map(|d| { let t = d.clone(); view! { <p class="pc-draw mono muted" data-testid="pc-drawing" title=t>{d}</p> } })}
            <div class="pc-row" title=format!("{resolved}/{total} {}. {}", tr("c\u{e2}bles r\u{e9}solus"), tr("Derni\u{e8}re sauvegarde : aucune"))><span class="mono muted" data-testid="pc-progress">{format!("{resolved}/{total}")}</span>{status}</div>
        </section>
    }
}

/// Explorer (left panel): drawings and cables first, then the project state,
/// quick actions and integrations. The toolbar button hides it entirely; the
/// state lives in `Workspace`.
#[allow(clippy::too_many_arguments)]
fn sidebar(
    ws: Workspace,
    section: RwSignal<Section>,
    project: String,
    drawing: Option<String>,
    resolved: usize,
    total: usize,
    thumb: Option<AnyView>,
    on_import: Option<Callback<()>>,
    on_report: Option<Callback<()>>,
    objects: AnyView,
) -> impl IntoView {
    let collapsed = ws.sidebar_collapsed;
    let import = match on_import {
        Some(cb) => view! {
            <button type="button" class="qa" data-testid="qa-import"
                title=tr("Ouvrir un DWG ou DXF") on:click=move |_| cb.run(())>
                {icons::upload()}<span class="nav-label">{tr("Ouvrir un DWG ou DXF")}</span>
            </button>
        }
        .into_any(),
        None => view! {
            <button type="button" class="qa" data-testid="qa-import" disabled=true
                title=tr("Ouvrir un DWG ou DXF : pas de source de plans dans cette version")>
                {icons::upload()}<span class="nav-label">{tr("Ouvrir un DWG ou DXF")}</span>
            </button>
        }
        .into_any(),
    };
    view! {
        <aside class="sidebar" aria-label=tr("Menu lat\u{e9}ral")>
            <Show when=move || !collapsed.get()>
                <crate::pane_resize::PaneResize width=ws.sidebar_width edge=crate::pane_resize::Edge::Right
                    min=crate::pane_resize::SIDEBAR_MIN max=crate::pane_resize::SIDEBAR_MAX default=crate::pane_resize::SIDEBAR_DEFAULT
                    other=Signal::derive(move || if ws.context_open.get() { ws.context_width.get() } else { 0.0 })
                    label=tr("Redimensionner le menu lat\u{e9}ral") testid="sidebar-resize" />
            </Show>
            <div class="pane-head"><h2>{tr("Explorateur")}</h2></div>
            <div class="sb-body">
                {project_card(project, drawing, resolved, total, thumb)}
                {objects}
                <details class="tree-node integ">
                    <summary><span class="obj-name">{tr("Int\u{e9}grations")}</span></summary>
                    <crate::menu_ui::IntegrationChips />
                </details>
                {nav(section)}
            </div>
                <section class="quick" aria-label=tr("Actions rapides")>
                    <div class="qa-grid">
                        <button type="button" class="qa" data-testid="qa-palette"
                            title=tr("Palette de commandes (Ctrl+K)") aria-keyshortcuts="Control+K"
                            on:click=move |_| ws.palette_open.set(true)>
                            {icons::search()}<span class="nav-label">{tr("Commandes")}</span>
                        </button>
                        {import}
                        <button type="button" class="qa" disabled=true data-testid="qa-new"
                            title=tr("Nouveau projet : concept, magasin de projets \u{e0} venir")>
                            {icons::file_plus()}<span class="nav-label">{tr("Nouveau projet")}</span>
                        </button>
                        <button type="button" class="qa" disabled=on_report.is_none() data-testid="qa-report"
                            title=if on_report.is_some() { tr("Exporter le rapport : CSV, Excel ou PDF") } else { tr("Exporter le rapport : \u{e0} venir (M3)") }
                            on:click=move |_| if let Some(cb) = on_report { cb.run(()) }>
                            {icons::download()}<span class="nav-label">{tr("Exporter le rapport")}</span>
                        </button>
                    </div>
                </section>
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
/// engine left, the ten workspaces in the middle, the core's cable counts,
/// the offline state and Settings right.
fn page_bar(
    section: RwSignal<Section>,
    engine: Option<String>,
    resolved: usize,
    total: usize,
) -> impl IntoView {
    view! {
        <footer class="pagebar">
            <div class="pb-brand">
                <span class="logo" aria-hidden="true">{icons::brand()}</span>
                <div class="sb-title"><h1>{tr("StageBay")}</h1>
                    <span class="muted" data-testid="engine-version">{engine.map(|v| format!("{} {v}", tr("Moteur")))}</span></div>
            </div>
            {workspace_bar(section)}
            <div class="pb-status" role="group" aria-label=tr("Barre d'\u{e9}tat")>
                <span class="pb-counts">
                    <span data-testid="status-cables">{format!("{} {resolved} {} / {total}", tr("C\u{e2}bles"), tr("r\u{e9}solus"))}</span>
                    {(total > resolved).then(|| view! { <span class="warn" data-testid="status-unresolved">{format!("{} {}", total - resolved, tr("non r\u{e9}solu(s)"))}</span> })}
                </span>
                <span class="offline" title=tr("Aucune permission r\u{e9}seau ; CSP limit\u{e9}e \u{e0} l'application")><span class="dot ok" aria-hidden="true"></span>{tr("Hors-ligne")}</span>
                <button type="button" class="gear" data-testid="open-settings" aria-label=tr("R\u{e9}glages") title=tr("R\u{e9}glages")
                    aria-current=move || (section.get() == Section::Settings).then_some("page")
                    on:click=move |_| section.set(Section::Settings)>{icons::gear()}</button>
            </div>
        </footer>
    }
}

/// Title strip of the viewer: zoom, cursor and units left, the drawing in the
/// middle, and the length readout right, where an editor shows the timecode:
/// the selected cable, or the project total when nothing is selected. Core
/// values only.
fn viewer_head(
    ws: Workspace,
    drawing: String,
    drawing_open: bool,
    selected: Signal<Option<String>>,
    all: StoredValue<Vec<RouteEntry>>,
    summary: Option<TakeoffSummaryDto>,
) -> impl IntoView {
    let units = ws.units;
    let readout = move || {
        let entry = selected
            .get()
            .and_then(|id| all.with_value(|v| v.iter().find(|e| e.route_id == id).cloned()));
        let (what, value) = match entry {
            Some(e) => {
                let um = e
                    .result
                    .required_length_um
                    .filter(|_| shows_resolved(&e.result));
                (
                    e.route_id,
                    um.map(|v| crate::format::format_length(v, units.get())),
                )
            }
            None => {
                let s = summary.as_ref()?;
                if s.resolved_count == 0 {
                    return None;
                }
                let text = match s.total_required_resolved_um {
                    Some(v) => crate::format::format_length(v, units.get()),
                    None => tr("D\u{c9}PASSEMENT 2^53 \u{b5}m").to_string(),
                };
                (tr("Total r\u{e9}solu").to_string(), Some(text))
            }
        };
        Some(match value {
            Some(v) => view! { <span class="ro-what">{what}</span><span class="ro-value">{v}</span> }.into_any(),
            None => view! { <span class="ro-what">{what}</span><span class="ro-value unresolved">{unresolved()}</span> }.into_any(),
        })
    };
    let zoom_text = move || {
        if drawing_open {
            format!("{:.0} %", ws.zoom.get() * 100.0)
        } else {
            "\u{2014}".to_string()
        }
    };
    view! {
        <div class="viewer-head" data-testid="plan-pane-head">
            <div class="vh-left">
                <span data-testid="pill-zoom" aria-label=move || format!("{}{}", tr("Zoom : "), zoom_text()) title=tr("Zoom d'affichage du plan (100 % = dessin ajust\u{e9})")>
                    {zoom_text}
                </span>
                <span data-testid="pill-units">{move || format!("{} : {}", tr("Unit\u{e9}s"), units.get().label())}</span>
                <span class="vh-coords" data-testid="pill-coords" title=tr("Position du curseur sur le plan, en unit\u{e9}s du dessin")>
                    "X, Y : "
                    {move || match ws.cursor.get() {
                        Some([x, y]) if drawing_open => format!("{x:.1}, {y:.1}"),
                        _ => "\u{2014}".to_string(),
                    }}
                </span>
            </div>
            <h2 class="vh-name" title=drawing.clone()>{drawing.clone()}</h2>
            <div class="readout" data-testid="viewer-readout" role="status">{readout}</div>
        </div>
    }
}

/// Right end of the tool ribbon: background switch (PDF is a concept) and the
/// "Vue" menu (units, equipment tags).
fn ribbon_view_group(ws: Workspace, view_open: RwSignal<bool>, blocking: usize) -> impl IntoView {
    let units = ws.units;
    let show_tags = ws.show_tags;
    view! {
        {(blocking > 0).then(|| view! { <span class="pill bad" data-testid="blocking-count">{format!("{blocking} {}", tr("c\u{e2}ble(s) non r\u{e9}solu(s)"))}</span> })}
        <div class="seg-control" role="group" aria-label=tr("Fond de plan")>
            <button type="button" aria-pressed="true">"DXF"</button>
            <button type="button" disabled=true title=tr("fond PDF : \u{e0} venir")>"PDF"</button>
        </div>
        <span class="chip concept mini" title=tr("fond PDF : \u{e0} venir")>{tr("\u{e0} venir")}</span>
        <div class="pop-wrap vue-wrap">
            <button type="button" class="btn" data-testid="vue-toggle" aria-haspopup="true"
                aria-expanded=move || view_open.get().to_string()
                on:click=move |_| view_open.update(|o| *o = !*o)>
                {tr("Vue")}{icons::chevron_down()}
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
    let blocking_routes = total - resolved;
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
                C::OpenSettings | C::ImportPullSheet => section.set(Section::Settings),
                C::OpenProjects => section.set(Section::Projects),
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
    let _ = open_search;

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
            let open = ws.palette_open.get_untracked();
            if !open && ev.key() == "Escape" && view_open.get_untracked() {
                // Consumed: the workspace handler must not also deselect.
                ev.prevent_default();
                view_open.set(false);
                return;
            }
            let ctrl = ev.ctrl_key() || ev.meta_key();
            let Some(chord) = Chord::from_event(&ev.key(), ctrl, ev.alt_key(), ev.shift_key())
            else {
                return;
            };
            let typing = crate::workspace::typing_in_field(&ev);
            let Some(action) = ws
                .keymap
                .with_untracked(|km| dispatch(km, &chord, typing, true, open))
                .filter(|a| a.scope() == Scope::Global)
            else {
                return;
            };
            ev.prevent_default();
            match action {
                Action::Palette => {
                    ws.view_open.set(false);
                    ws.palette_open.update(|o| *o = !*o);
                }
                Action::ToggleSidebar => ws.sidebar_collapsed.update(|c| *c = !*c),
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
                <h2>{move || match ws.selection.get() {
                    Selection::None => tr("Inspecteur"),
                    Selection::Route(_) => tr("D\u{e9}tails du parcours"),
                    Selection::Object(_) => tr("D\u{e9}tails de l'objet"),
                }}</h2>
                {move || (ws.selection.get() != Selection::None).then(|| view! {
                    <button type="button" class="btn icon-btn" data-testid="ctx-back"
                        aria-label=tr("Fermer le d\u{e9}tail") title=tr("Fermer (\u{c9}chap)")
                        on:click=move |_| ws.selection.set(Selection::None)>{icons::close()}</button>
                })}
            </div>
            <div class="ctx-body">
                <div class="ctx-plan" class:hidden=move || current().is_some() || matches!(ws.selection.get(), Selection::Object(_))>
                    {summary_donut(dash_summary.clone())}
                    <RouteList entries=list selected=selected on_select=select filter=Signal::from(search) />
                    {match inventory {
                        Some(v) => v,
                        None => view! {
                            <NotBuilt title=tr("Calques CAO (DXF)") note=tr("Import DXF dans l'application : M2.3. Validation sur un vrai plan bloqu\u{e9}e par B1 (\u{e9}chantillon autoris\u{e9}).") />
                            <NotBuilt title=tr("Blocs \u{e9}quipements (INSERT)") note=tr("Liste des blocs, poign\u{e9}es CAO et empreinte SHA-256 de l'original : M1.3 et M2.3.") />
                        }.into_any(),
                    }}
                </div>
                {move || match (current(), ws.selection.get()) {
                    (Some(e), _) => {
                        let m = margins.with_value(|v| v.iter().find(|m| m.route_id == e.route_id).map(|m| m.margin_um));
                        view! { <RouteDetails entry=e units=units.get() margin_um=m tab=tab inventory=stock project=project_ctl /> }.into_any()
                    }
                    (None, Selection::Object(id)) => match object_panel {
                        Some(cb) => cb.run(id),
                        None => view! { <NotBuilt title=tr("Objet du dessin") note=tr("Le panneau d'objet n'est pas encore branch\u{e9}.") /> }.into_any(),
                    },
                    _ => ().into_any(),
                }}
            </div>
            <details class="ctx-export">
                <summary>{icons::download()}<span>{tr("Exporter")}</span></summary>
                {match project_ctl {
                    Some(ctl) => view! { <ExportAside ctl=ctl /> }.into_any(),
                    None => view! { <ExportOptions /> }.into_any(),
                }}
            </details>
        </aside>
    }.into_any();
    let ribbon = view! {
        <div class="ribbon" role="toolbar" aria-label=tr("Outils du plan")>
            <div class="tool-slot" data-testid="tool-slot">{tools}</div>
            <span class="spacer"></span>
            {ribbon_view_group(ws, view_open, blocking_routes)}
        </div>
    }
    .into_any();
    let centre_drawing = drawing.clone().unwrap_or_else(|| tr("Aucun dessin").into());
    let centre = view! {
        <div class="ws-centre">
            {project_ctl.map(|ctl| view! { <crate::drawing_tabs::DrawingTabs ctl=ctl /> })}
            {viewer_head(ws, centre_drawing, drawing_open, selected, all, summary.clone())}
            <div class="plan">
                {match plan {
                    Some(p) => p,
                    None => view! {
                        <div class="plan-empty">
                            <NotBuilt title=tr("Aucun dessin ouvert") note=tr("Ouvrez le plan de la salle en DWG ou en DXF : il s'affiche ici, et les c\u{e2}bles se tracent dessus.") />
                            {on_import.map(|cb| view! {
                                <button type="button" class="btn primary" data-testid="viewer-open-drawing" on:click=move |_| cb.run(())>
                                    {icons::folder()}{tr("Ouvrir un DWG ou DXF")}
                                </button>
                            })}
                        </div>
                    }.into_any(),
                }}
            </div>
        </div>
    }.into_any();
    let workspace = view! {
        <div class="section ws-wrap" class:hidden=at(Section::Drawings)>
            <div class="ws">
                {centre}
                {context}
                {ribbon}
                <TakeoffPanel summary=summary entries=table units=units_signal open=drawer height=ws.dock_height tab=ws.bottom_tab
                    on_select=select selected=selected filter=ws.filter search=search search_ref=search_ref
                    on_export=go_reports
                    issues=project_ctl.filter(|c| c.open.get_untracked()).map(|c| c.takeoff.issues) />
            </div>
        </div>
    }.into_any();
    let bar_project = project_name.clone();
    let bar_drawing = drawing.clone();
    let side_project = project_name.clone();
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
        section,
        side_project,
        side_drawing,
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
    let pages = page_bar(section, engine, resolved_total.0, resolved_total.1).into_any();
    let sections = move || {
        match section.get() {
        Section::Drawings => ().into_any(),
        Section::Dashboard => view! {
            <Dashboard project=dash_project.clone() project_path=project_path.clone() drawing=dash_drawing.clone() summary=dash_summary.clone() units=units_signal />
        }.into_any(),
        Section::Projects => view! { <ProjectsSection has_toolbar=has_toolbar /> }.into_any(),
        Section::Takeoff => view! {
            <TakeoffSection entries=all.get_value() units=units_signal selected=selected on_select=focus project=project_ctl
                search=search filter=ws.filter selection=ws.takeoff_selection types=stock.map(|s| s.choices()).unwrap_or_default()
                group_by=ws.takeoff_group collapsed=ws.takeoff_collapsed />
        }.into_any(),
        Section::Library => {
            let ctl = project_ctl.map(|c| c.library).filter(|c| c.open.get());
            view! { <crate::library_ui::LibrarySection ctl=ctl /> }.into_any()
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
        Section::Cues => view! { <crate::cue_ui::CuesSection ctl=project_ctl.filter(|c| c.open.get()) /> }.into_any(),
        Section::Live => view! { <crate::live_ui::LiveSection ctl=project_ctl.filter(|c| c.open.get()) /> }.into_any(),
        Section::SystemDesign => view! { <crate::concept_ui::SystemDesign ctl=project_ctl.filter(|c| c.open.get()) /> }.into_any(),
        Section::Gear => view! { <crate::gear_ui::GearSection ctl=project_ctl.filter(|c| c.open.get()) /> }.into_any(),
        Section::VideoLed => view! { <crate::ledwall_ui::VideoLedWorkspace ctl=project_ctl.filter(|c| c.open.get()) /> }.into_any(),
        Section::Audio => view! { <crate::audio_ui::AudioWorkspace /> }.into_any(),
        Section::MediaServer | Section::Network | Section::Documentation => {
            view! { <crate::concept_ui::ConceptWorkspace section=section.get() /> }.into_any()
        }
        Section::Production => {
            let open = Signal::derive(move || project_ctl.is_some_and(|c| c.open.get()));
            view! { <crate::production_ui::ProductionSection open=open /> }.into_any()
        }
        Section::Settings => view! { <SettingsSection units=units stock=stock project=project_ctl keys=Some(ws) /> }.into_any(),
    }
    };
    let main = view! {
        <div class="main">
            {error.map(|e| view! { <p role="alert" class="blockers app-error">{e}</p> })}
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
            class:edit=move || section.get() == Section::Drawings
            class:no-ctx=move || !ws.context_open.get()
            data-text=move || crate::typography::signal().get().code()
            style:--sb-w=move || format!("{:.0}px", ws.sidebar_width.get())
            style:--ctx-w=move || format!("{:.0}px", ws.context_width.get())>
            <crate::menu_ui::MenuBar ws=ws section=section />
            {side}
            {top}
            {main}
            {pages}
            {palette}
        </div>
    }
}

fn summary_donut(summary: Option<TakeoffSummaryDto>) -> Option<AnyView> {
    summary.map(|s| {
        view! { <StatusCounts resolved=s.resolved_count unresolved=s.unresolved_route_ids.len() as u32 /> }.into_any()
    })
}
