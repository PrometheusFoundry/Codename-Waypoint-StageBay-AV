//! Application shell: title bar, project toolbar and the screen layout.

use crate::components::*;
use crate::format::UnitMode;
use crate::icons;
use crate::sections::*;
use crate::workspace_state::{Section, Selection, Workspace};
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
        <section aria-label="Projet" class="project-toolbar">
            <label>
                <span class="eyebrow">"Projet (.cablepath)"</span>
                <input
                    type="text"
                    class="mono"
                    data-testid="project-path"
                    placeholder="C:\\Projets\\Salle517.cablepath"
                    value=path.get_untracked()
                    prop:value=move || path.get()
                    on:input=move |ev| set_path.set(event_target_value(&ev))
                />
            </label>
            {button(ProjectAction::New, "Nouveau projet")}
            {button(ProjectAction::Open, "Ouvrir")}
            {button(ProjectAction::SaveDemo, "Enregistrer la d\u{e9}mo synth\u{e9}tique")}
            <p class="muted small" data-testid="active-project">
                {move || match active_path.get() {
                    Some(p) => format!("Projet actif : {p}"),
                    None => "Projet actif : \u{e9}chantillon synth\u{e9}tique int\u{e9}gr\u{e9} (non enregistr\u{e9})".to_string(),
                }}
            </p>
            {move || error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="project-error">{e}</p> })}
        </section>
    }
    .into_any()
}

/// A `.dxf` name in the `project` prop is a drawing, not a project folder
/// (the demo and desktop shells pass the open drawing's file name there).
fn is_drawing_name(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".dxf")
}

/// Top bar: what is true now, never the design's target state. The save chip
/// is honest: traced routes live in memory only today.
fn title_bar(
    project: String,
    drawing: Option<String>,
    synthetic: bool,
    engine: Option<String>,
) -> impl IntoView {
    let drawing_class = if drawing.is_some() {
        "name mono"
    } else {
        "name none"
    };
    view! {
        <header class="titlebar">
            <div class="brand">
                <span class="logo" aria-hidden="true">{icons::brand()}</span>
                <h1>"CablePath AV"</h1>
            </div>
            <span class="crumb" title=project.clone()>
                <span class="eyebrow">"Projet"</span>
                <span class="name mono" data-testid="project-name">{crate::format::project_folder_name(&project).to_string()}</span>
            </span>
            <span class="crumb">
                <span class="eyebrow">"Dessin"</span>
                <span class=drawing_class data-testid="drawing-name">
                    {drawing.unwrap_or_else(|| "Aucun dessin".into())}
                </span>
            </span>
            <span class="spacer"></span>
            {synthetic.then(|| view! { <span class="chip warn synthetic" role="note">"SYNTHETIC SAMPLE DATA \u{b7} DONN\u{c9}ES D'EXEMPLE SYNTH\u{c9}TIQUES"</span> })}
            <span class="chip warn" data-testid="save-state" title="Les c\u{e2}bles trac\u{e9}s restent en m\u{e9}moire : aucune sauvegarde n'est faite">"Non enregistr\u{e9} \u{b7} en m\u{e9}moire"</span>
            <span class="chip warn" title="Les r\u{e9}visions fig\u{e9}es arrivent avec M1.5">"Brouillon \u{b7} non fig\u{e9}"</span>
            <span class="muted mono" data-testid="engine-version">{engine.map(|v| format!("Moteur {v}"))}</span>
        </header>
    }
}

const SECTIONS: [(Section, &str); 6] = [
    (Section::Dashboard, "Tableau de bord"),
    (Section::Projects, "Projets"),
    (Section::Drawings, "Plans"),
    (Section::Takeoff, "Takeoff"),
    (Section::Reports, "Rapports"),
    (Section::Settings, "R\u{e9}glages"),
];

fn section_icon(s: Section) -> AnyView {
    match s {
        Section::Dashboard => icons::dashboard().into_any(),
        Section::Projects => icons::folder().into_any(),
        Section::Drawings => icons::map().into_any(),
        Section::Takeoff => icons::table().into_any(),
        Section::Reports => icons::report().into_any(),
        Section::Settings => icons::sliders().into_any(),
    }
}

/// Left icon rail: one button per section.
fn rail(section: RwSignal<Section>) -> impl IntoView {
    let buttons = SECTIONS
        .iter()
        .map(|(s, label)| {
            let s = *s;
            view! {
                <button
                    type="button"
                    aria-label=*label
                    data-tip=*label
                    data-testid=format!("rail-{s:?}").to_lowercase()
                    aria-current=move || (section.get() == s).then_some("page")
                    on:click=move |_| section.set(s)
                >
                    {section_icon(s)}
                </button>
            }
        })
        .collect_view();
    view! { <nav class="rail" aria-label="Sections">{buttons}</nav> }
}

/// Bottom status bar: cursor, units, zoom and the core's cable counts.
fn status_bar(
    ws: Workspace,
    units: Signal<UnitMode>,
    drawing_open: bool,
    resolved: usize,
    total: usize,
) -> impl IntoView {
    view! {
        <footer class="statusbar" aria-label="Barre d'\u{e9}tat">
            <span data-testid="pill-coords" title="Position du curseur sur le plan, en unit\u{e9}s du dessin">
                "X, Y : "
                <span class="mono">{move || match ws.cursor.get() {
                    Some([x, y]) if drawing_open => format!("{x:.1}, {y:.1}"),
                    _ => "\u{2014}".to_string(),
                }}</span>
            </span>
            <span data-testid="pill-units">{move || format!("Unit\u{e9}s : {}", units.get().label())}</span>
            <span data-testid="pill-zoom" title="Zoom d'affichage du plan (100 % = dessin ajust\u{e9})">
                "Zoom : "
                <span class="mono">{move || if drawing_open { format!("{:.0} %", ws.zoom.get() * 100.0) } else { "\u{2014}".to_string() }}</span>
            </span>
            <span class="spacer"></span>
            <span data-testid="status-cables">{format!("C\u{e2}bles {resolved} r\u{e9}solus / {total}")}</span>
            <span class="ok" title="Aucune permission r\u{e9}seau ; CSP limit\u{e9}e \u{e0} l'application"><span class="dot ok" aria-hidden="true"></span>"Hors-ligne"</span>
        </footer>
    }
}

/// Screen body. `synthetic` shows the SYNTHETIC SAMPLE DATA chip.
///
/// Slots for the drawing workspace: `tools` (tool bar, left of the toolbar
/// row), `plan` (canvas), `inventory` (layers/blocks in the context panel) and
/// `object_panel` (context panel for a selected drawing object).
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
    /// Tool bar of the drawing workspace.
    #[prop(optional)]
    tools: Option<AnyView>,
    /// Context panel for `Selection::Object(id)`.
    #[prop(optional)]
    object_panel: Option<Callback<String, AnyView>>,
) -> impl IntoView {
    let ws = ws.unwrap_or_default();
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

    #[cfg(target_arch = "wasm32")]
    {
        // Ctrl+K: search cables. Escape: close the takeoff dock.
        let handle = window_event_listener(leptos::ev::keydown, move |ev| {
            if (ev.ctrl_key() || ev.meta_key()) && ev.key().eq_ignore_ascii_case("k") {
                ev.prevent_default();
                section.set(Section::Drawings);
                set_timeout(
                    move || {
                        if let Some(input) = search_ref.get() {
                            let _ = input.focus();
                        }
                    },
                    std::time::Duration::ZERO,
                );
            } else if ev.key() == "Escape" && !crate::workspace::typing_in_field(&ev) {
                drawer.set(false);
            }
        });
        on_cleanup(move || handle.remove());
    }

    let (project_name, drawing) = match project.filter(|p| !p.is_empty()) {
        Some(p) if is_drawing_name(&p) => (None, Some(p)),
        other => (other, None),
    };
    let project_path = project_name.clone();
    let project_name = project_name.unwrap_or_else(|| {
        if synthetic {
            "\u{c9}chantillon synth\u{e9}tique int\u{e9}gr\u{e9}".into()
        } else {
            "Aucun projet".into()
        }
    });
    let drawing_open = drawing.is_some();
    let has_toolbar = toolbar.is_some();
    let dash_project = project_name.clone();
    let dash_drawing = drawing.clone();
    let dash_summary = summary.clone();
    let takeoff_summary = summary.clone();
    let resolved_total = summary.as_ref().map_or((resolved, total), |s| {
        (s.resolved_count as usize, s.route_count as usize)
    });
    let units_signal: Signal<UnitMode> = units.into();
    let at = move |s: Section| move || section.get() != s;
    let context = view! {
                        <aside class="context" aria-label="Panneau de contexte">
                            <div class="ctx-head">
                                {move || match ws.selection.get() {
                                    Selection::None => view! { <h2>"Plan"</h2> }.into_any(),
                                    _ => view! {
                                        <button type="button" class="btn" data-testid="ctx-back" on:click=move |_| ws.selection.set(Selection::None)>
                                            {icons::chevron_left()}"Plan"
                                        </button>
                                    }.into_any(),
                                }}
                            </div>
                            <div class="ctx-body">
                                <div class="ctx-plan" class:hidden=move || current().is_some() || matches!(ws.selection.get(), Selection::Object(_))>
                                    {summary_donut(dash_summary.clone())}
                                    <RouteList entries=list selected=selected on_select=select filter=Signal::from(search) />
                                    {match inventory {
                                        Some(v) => v,
                                        None => view! {
                                            <NotBuilt title="Calques CAO (DXF)" note="Import DXF dans l'application : M2.3. Validation sur un vrai plan bloqu\u{e9}e par B1 (\u{e9}chantillon autoris\u{e9})." />
                                            <NotBuilt title="Blocs \u{e9}quipements (INSERT)" note="Liste des blocs, poign\u{e9}es CAO et empreinte SHA-256 de l'original : M1.3 et M2.3." />
                                        }.into_any(),
                                    }}
                                </div>
                                {move || match (current(), ws.selection.get()) {
                                    (Some(e), _) => {
                                        let m = margins.with_value(|v| v.iter().find(|m| m.route_id == e.route_id).map(|m| m.margin_um));
                                        view! { <Inspector entry=e units=units.get() margin_um=m tab=tab /> }.into_any()
                                    }
                                    (None, Selection::Object(id)) => match object_panel {
                                        Some(cb) => cb.run(id),
                                        None => view! { <NotBuilt title="Objet du dessin" note="Le panneau d'objet n'est pas encore branch\u{e9}." /> }.into_any(),
                                    },
                                    _ => ().into_any(),
                                }}
                            </div>
                        </aside>
    }.into_any();
    let ws_toolbar = view! {
                            <div class="ws-toolbar" role="toolbar" aria-label="Outils du plan">
                                <div class="tool-slot" data-testid="tool-slot">{tools}</div>
                                <span class="spacer"></span>
                                {(blocking_routes > 0).then(|| view! { <span class="pill bad" data-testid="blocking-count">{format!("{blocking_routes} c\u{e2}ble(s) non r\u{e9}solu(s)")}</span> })}
                                <UnitControl units=units />
                                <label class="search">
                                    {icons::search()}
                                    <input type="search" class="mono" node_ref=search_ref aria-label="Rechercher un c\u{e2}ble" placeholder="ID ou libell\u{e9} (Ctrl+K)"
                                        prop:value=move || search.get()
                                        on:input=move |ev| search.set(event_target_value(&ev)) />
                                </label>
                            </div>
    }.into_any();
    let centre = view! {
                            <div class="ws-centre">
                                <div class="plan">
                                    {match plan {
                                        Some(p) => p,
                                        None => view! { <NotBuilt title="Plan CAO 2D" note="Aucun dessin ouvert. Le plan, les calques et le tra\u{e7}age des c\u{e2}bles s'affichent quand un DXF est import\u{e9}. Rien n'est dessin\u{e9} sans g\u{e9}om\u{e9}trie r\u{e9}elle." /> }.into_any(),
                                    }}
                                </div>
                                {move || current().map(|e| view! { <RouteStrip result=e.result /> })}
                            </div>
    }.into_any();
    let workspace = view! {
                <div class="section ws-wrap" class:hidden=at(Section::Drawings)>
                    <div class="ws">
                        <div class="ws-col">
                            {ws_toolbar}
                            {centre}
                            <TakeoffDrawer summary=summary entries=table units=units_signal open=drawer height=ws.dock_height on_select=select selected=selected />
                        </div>
                        {context}
                    </div>
                </div>
    }.into_any();
    view! {
        <div class="cc">
            {title_bar(project_name, drawing, synthetic, engine)}
            {rail(section)}
            <div class="main">
                {error.map(|e| view! { <p role="alert" class="blockers app-error">{e}</p> })}
                <div class="cmd-strip" class:hidden=move || !matches!(section.get(), Section::Drawings | Section::Projects)>{toolbar}</div>
                // The drawing workspace stays mounted (hidden) while another
                // section shows, so the canvas and its state are not rebuilt.
                {workspace}
                {move || match section.get() {
                    Section::Drawings => ().into_any(),
                    Section::Dashboard => view! {
                        <Dashboard project=dash_project.clone() project_path=project_path.clone() drawing=dash_drawing.clone() summary=dash_summary.clone() units=units_signal />
                    }.into_any(),
                    Section::Projects => view! { <ProjectsSection has_toolbar=has_toolbar /> }.into_any(),
                    Section::Takeoff => view! {
                        <TakeoffSection summary=takeoff_summary.clone() entries=all.get_value() units=units_signal selected=selected on_select=select />
                    }.into_any(),
                    Section::Reports => view! { <ReportsSection entries=all.get_value() units=units_signal /> }.into_any(),
                    Section::Settings => view! { <SettingsSection units=units /> }.into_any(),
                }}
            </div>
            {status_bar(ws, units_signal, drawing_open, resolved_total.0, resolved_total.1)}
        </div>
    }
}

fn summary_donut(summary: Option<TakeoffSummaryDto>) -> Option<AnyView> {
    summary.map(|s| {
        view! { <StatusDonut resolved=s.resolved_count unresolved=s.unresolved_route_ids.len() as u32 /> }.into_any()
    })
}
