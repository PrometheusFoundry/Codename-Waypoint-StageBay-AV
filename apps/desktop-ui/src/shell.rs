//! Application shell: title bar, project toolbar and the screen layout.

use crate::components::*;
use crate::format::UnitMode;
use crate::icons;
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

/// Title bar badges: what is true now, never the design's target state.
fn title_bar(project: String, engine: Option<String>) -> impl IntoView {
    view! {
        <header class="titlebar">
            <div class="brand">
                <span class="logo" aria-hidden="true">{icons::brand()}</span>
                <h1>"CablePath AV"</h1>
            </div>
            <span class="project-name mono" data-testid="project-name" title=project.clone()>
                {crate::format::project_folder_name(&project).to_string()}
            </span>
            <span class="spacer"></span>
            <span class="chip ok" title="Aucune permission r\u{e9}seau ; CSP limit\u{e9}e \u{e0} l'application"><span class="dot ok" aria-hidden="true"></span>"Hors-ligne"</span>
            <span class="chip warn" title="Les r\u{e9}visions fig\u{e9}es arrivent avec M1.5">"Brouillon \u{b7} non fig\u{e9}"</span>
            <span class="muted mono" data-testid="engine-version">{engine.map(|v| format!("Moteur {v}"))}</span>
        </header>
    }
}

/// Screen body. `synthetic` shows the SYNTHETIC SAMPLE DATA banner.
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
    /// Route selected first (default: the first route).
    #[prop(optional)]
    initial_selected: Option<String>,
) -> impl IntoView {
    let first = initial_selected
        .filter(|id| entries.iter().any(|e| &e.route_id == id))
        .or_else(|| entries.first().map(|e| e.route_id.clone()));
    let (selected, set_selected) = signal(first);
    let units = RwSignal::new(UnitMode::Both);
    let tab = RwSignal::new(InspectorTab::Formula);
    let drawer = RwSignal::new(false);
    let search = RwSignal::new(String::new());
    let search_ref = NodeRef::<leptos::html::Input>::new();
    let list = entries.clone();
    let table = entries.clone();
    let all = StoredValue::new(entries);
    let margins = StoredValue::new(summary.clone().map(|s| s.margins).unwrap_or_default());
    let engine = all.with_value(|v| v.first().map(|e| e.result.engine_version.clone()));
    let blocking_routes =
        all.with_value(|v| v.iter().filter(|e| !shows_resolved(&e.result)).count());
    let current = move || {
        let sel = selected.get()?;
        all.with_value(|v| v.iter().find(|e| e.route_id == sel).cloned())
    };
    let select = Callback::new(move |id| set_selected.set(Some(id)));

    #[cfg(target_arch = "wasm32")]
    {
        // Ctrl+K: search cables. Escape: close the takeoff drawer.
        let handle = window_event_listener(leptos::ev::keydown, move |ev| {
            if (ev.ctrl_key() || ev.meta_key()) && ev.key().eq_ignore_ascii_case("k") {
                ev.prevent_default();
                if let Some(input) = search_ref.get() {
                    let _ = input.focus();
                }
            } else if ev.key() == "Escape" {
                drawer.set(false);
            }
        });
        on_cleanup(move || handle.remove());
    }

    let unit_button = move |m: UnitMode| {
        view! {
            <button type="button" aria-pressed=move || if units.get() == m { "true" } else { "false" } on:click=move |_| units.set(m)>
                {m.label()}
            </button>
        }
    };
    let project_name = project.filter(|p| !p.is_empty()).unwrap_or_else(|| {
        if synthetic {
            "\u{c9}chantillon synth\u{e9}tique int\u{e9}gr\u{e9}".into()
        } else {
            "Aucun projet".into()
        }
    });
    view! {
        <div class="cc">
            {title_bar(project_name, engine)}
            <div class="toolbar" role="toolbar" aria-label="Commandes">
                <div class="seg-control" role="group" aria-label="Unit\u{e9}s">
                    <span class="eyebrow">"Unit\u{e9}"</span>
                    {unit_button(UnitMode::Metres)}
                    {unit_button(UnitMode::Micrometres)}
                    {unit_button(UnitMode::Both)}
                </div>
                {toolbar}
                <label class="search">
                    {icons::search()}
                    <input type="search" class="mono" node_ref=search_ref aria-label="Rechercher un c\u{e2}ble" placeholder="ID ou libell\u{e9} (Ctrl+K)"
                        prop:value=move || search.get()
                        on:input=move |ev| search.set(event_target_value(&ev)) />
                </label>
            </div>
            {synthetic.then(|| view! { <p class="synthetic-banner" role="note">"SYNTHETIC SAMPLE DATA \u{b7} DONN\u{c9}ES D'EXEMPLE SYNTH\u{c9}TIQUES"</p> })}
            {error.map(|e| view! { <p role="alert" class="blockers app-error">{e}</p> })}
            <KpiRibbon summary=summary.clone() units=units.into() />
            <main class="workspace">
                <aside class="pane left" aria-label="Panneau projet">
                    {summary.clone().map(|s| view! { <StatusDonut resolved=s.resolved_count unresolved=s.unresolved_route_ids.len() as u32 /> }.into_any())}
                    <RouteList entries=list selected=selected.into() on_select=select filter=Signal::from(search) />
                    {match inventory {
                        Some(v) => v,
                        None => view! {
                            <NotBuilt title="Calques CAO (DXF)" note="Import DXF dans l'application : M2.3. Validation sur un vrai plan bloqu\u{e9}e par B1 (\u{e9}chantillon autoris\u{e9})." />
                    <NotBuilt title="Blocs \u{e9}quipements (INSERT)" note="Liste des blocs, poign\u{e9}es CAO et empreinte SHA-256 de l'original : M1.3 et M2.3." />
                        }.into_any(),
                    }}
                </aside>
                <section class="pane center" aria-label="Espace de travail">
                    <div class="pill-row">
                        <span class="pill">"Sch\u{e9}ma du parcours \u{b7} valeurs du moteur"</span>
                        {(blocking_routes > 0).then(|| view! { <span class="pill bad" data-testid="blocking-count">{format!("{blocking_routes} c\u{e2}ble(s) non r\u{e9}solu(s)")}</span> })}
                        {move || selected.get().map(|s| view! { <span class="pill sel mono">"S\u{e9}lection : "{s}</span> })}
                    </div>
                    {move || current().map(|e| view! { <RouteStrip result=e.result /> })}
                    <div class="plan">
                        {match plan {
                            Some(p) => p,
                            None => view! { <NotBuilt title="Plan CAO 2D" note="Aucun dessin ouvert. Le plan, les calques et le tra\u{e7}age des c\u{e2}bles s'affichent quand un DXF est import\u{e9}. Rien n'est dessin\u{e9} sans g\u{e9}om\u{e9}trie r\u{e9}elle." /> }.into_any(),
                        }}
                    </div>
                </section>
                {move || match current() {
                    Some(e) => {
                        let m = margins.with_value(|v| v.iter().find(|m| m.route_id == e.route_id).map(|m| m.margin_um));
                        view! { <Inspector entry=e units=units.get() margin_um=m tab=tab /> }.into_any()
                    }
                    None => view! { <aside class="pane right"><p class="muted">"Aucun c\u{e2}ble s\u{e9}lectionn\u{e9}."</p></aside> }.into_any(),
                }}
            </main>
            <TakeoffDrawer summary=summary entries=table units=units.into() open=drawer on_select=select />
        </div>
    }
}
